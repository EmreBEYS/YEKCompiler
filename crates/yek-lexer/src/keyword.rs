//! The keyword table.

/// Declares [`Keyword`] with its spelling and, for keywords outside the V1 subset,
/// the feature id in `docs/c-subset.md` that explains why.
macro_rules! keywords {
    (
        in { $( $iv:ident = $is:literal ),* $(,)? }
        out { $( $ov:ident = $os:literal => $oid:literal ),* $(,)? }
    ) => {
        /// A C17 keyword. All C17 keywords are recognised so that an unsupported one can be
        /// reported as `unsupported` (c-subset rule 2) instead of being taken for an identifier.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Keyword {
            $(
                #[doc = concat!("`", $is, "` (in the V1 subset)")]
                $iv,
            )*
            $(
                #[doc = concat!("`", $os, "` (not in V1, see ", $oid, ")")]
                $ov,
            )*
        }

        impl Keyword {
            /// Every keyword, supported ones first.
            pub const ALL: &'static [Keyword] = &[ $(Keyword::$iv,)* $(Keyword::$ov,)* ];

            /// Source spelling.
            pub fn as_str(self) -> &'static str {
                match self {
                    $( Keyword::$iv => $is, )*
                    $( Keyword::$ov => $os, )*
                }
            }

            /// Feature id (e.g. `"STMT-09"`) of the `OUT` row that excludes this keyword,
            /// or `None` if the keyword is part of the V1 subset.
            pub fn unsupported_feature(self) -> Option<&'static str> {
                match self {
                    $( Keyword::$iv => None, )*
                    $( Keyword::$ov => Some($oid), )*
                }
            }
        }
    };
}

keywords! {
    in {
        Void = "void", Char = "char", Short = "short", Int = "int", Long = "long",
        Signed = "signed", Unsigned = "unsigned", Bool = "_Bool",
        Struct = "struct", Enum = "enum",
        Typedef = "typedef", Extern = "extern", Static = "static", Const = "const",
        If = "if", Else = "else", While = "while", Do = "do", For = "for",
        Break = "break", Continue = "continue", Return = "return", Sizeof = "sizeof",
    }
    out {
        Switch = "switch" => "STMT-08", Case = "case" => "STMT-08", Default = "default" => "STMT-08",
        Goto = "goto" => "STMT-09",
        Float = "float" => "TYPE-11", Double = "double" => "TYPE-11",
        Complex = "_Complex" => "TYPE-11", Imaginary = "_Imaginary" => "TYPE-11",
        Union = "union" => "TYPE-12",
        Volatile = "volatile" => "TYPE-16", Restrict = "restrict" => "TYPE-16",
        Atomic = "_Atomic" => "TYPE-16", Alignas = "_Alignas" => "TYPE-16",
        Alignof = "_Alignof" => "TYPE-16", ThreadLocal = "_Thread_local" => "TYPE-16",
        Noreturn = "_Noreturn" => "TYPE-16", Inline = "inline" => "TYPE-16",
        Auto = "auto" => "TYPE-17", Register = "register" => "TYPE-17",
        StaticAssert = "_Static_assert" => "TYPE-18", Generic = "_Generic" => "TYPE-18",
    }
}

impl Keyword {
    /// Classifies an identifier spelling: `Some(kw)` if it is a keyword.
    pub fn from_ident(s: &str) -> Option<Keyword> {
        // Switch on length and first byte would be faster; the table is small and the
        // lexer is not a bottleneck yet (measure before optimising, Sprint 35).
        Keyword::ALL.iter().copied().find(|k| k.as_str() == s)
    }

    /// True if the keyword is part of the V1 subset.
    pub fn is_supported(self) -> bool {
        self.unsupported_feature().is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn c17_has_44_keywords() {
        // ISO C17 6.4.1 lists 44 keywords.
        assert_eq!(Keyword::ALL.len(), 44);
    }

    #[test]
    fn spellings_are_unique_and_round_trip() {
        let mut seen = BTreeSet::new();
        for &k in Keyword::ALL {
            assert!(seen.insert(k.as_str()), "duplicate spelling {}", k.as_str());
            assert_eq!(Keyword::from_ident(k.as_str()), Some(k));
        }
    }

    #[test]
    fn identifiers_are_not_keywords() {
        for s in ["", "main", "Int", "INT", "ifx", "_bool", "Static", "int "] {
            assert_eq!(Keyword::from_ident(s), None, "{s:?}");
        }
    }

    #[test]
    fn support_classification() {
        assert!(Keyword::While.is_supported());
        assert!(Keyword::Bool.is_supported());
        assert!(!Keyword::Goto.is_supported());
        assert_eq!(Keyword::Goto.unsupported_feature(), Some("STMT-09"));
        assert_eq!(Keyword::Double.unsupported_feature(), Some("TYPE-11"));
        assert_eq!(Keyword::Switch.unsupported_feature(), Some("STMT-08"));
    }
}
