//! The punctuator table.

macro_rules! puncts {
    ( $( $v:ident = $s:literal ),* $(,)? ) => {
        /// A punctuator (operator or separator).
        ///
        /// Digraphs and trigraphs are not supported (LEX-07).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Punct {
            $( #[doc = concat!("`", $s, "`")] $v, )*
        }

        impl Punct {
            /// Every punctuator.
            pub const ALL: &'static [Punct] = &[ $(Punct::$v,)* ];

            /// Source spelling.
            pub fn as_str(self) -> &'static str {
                match self { $( Punct::$v => $s, )* }
            }
        }
    };
}

puncts! {
    LBracket = "[", RBracket = "]", LParen = "(", RParen = ")", LBrace = "{", RBrace = "}",
    Dot = ".", Arrow = "->", PlusPlus = "++", MinusMinus = "--",
    Amp = "&", Star = "*", Plus = "+", Minus = "-", Tilde = "~", Bang = "!",
    Slash = "/", Percent = "%", Shl = "<<", Shr = ">>",
    Lt = "<", Gt = ">", Le = "<=", Ge = ">=", EqEq = "==", Ne = "!=",
    Caret = "^", Pipe = "|", AmpAmp = "&&", PipePipe = "||",
    Question = "?", Colon = ":", Semi = ";", Ellipsis = "...",
    Assign = "=", StarAssign = "*=", SlashAssign = "/=", PercentAssign = "%=",
    PlusAssign = "+=", MinusAssign = "-=", ShlAssign = "<<=", ShrAssign = ">>=",
    AmpAssign = "&=", CaretAssign = "^=", PipeAssign = "|=",
    Comma = ",", Hash = "#", HashHash = "##",
}

impl Punct {
    /// Longest punctuator that is a prefix of `s` ("maximal munch", ISO 6.4 p4),
    /// together with its length in bytes.
    ///
    /// `a+++b` therefore starts with `++`, and `x>>=1` with `>>=`. Note that `..` is
    /// not a punctuator: it yields `.` and the lexer then sees the next `.` separately.
    pub fn match_prefix(s: &str) -> Option<(Punct, usize)> {
        Punct::ALL
            .iter()
            .copied()
            .filter(|p| s.starts_with(p.as_str()))
            .max_by_key(|p| p.as_str().len())
            .map(|p| (p, p.as_str().len()))
    }

    /// Exact lookup of a spelling.
    pub fn from_str_exact(s: &str) -> Option<Punct> {
        Punct::ALL.iter().copied().find(|p| p.as_str() == s)
    }

    /// True for `=` and the compound assignment operators (`assignment_operator` in the grammar).
    pub fn is_assignment(self) -> bool {
        use Punct::*;
        matches!(
            self,
            Assign
                | StarAssign
                | SlashAssign
                | PercentAssign
                | PlusAssign
                | MinusAssign
                | ShlAssign
                | ShrAssign
                | AmpAssign
                | CaretAssign
                | PipeAssign
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn spellings_are_unique_and_round_trip() {
        let mut seen = BTreeSet::new();
        for &p in Punct::ALL {
            assert!(seen.insert(p.as_str()), "duplicate {}", p.as_str());
            assert_eq!(Punct::from_str_exact(p.as_str()), Some(p));
            assert_eq!(Punct::match_prefix(p.as_str()), Some((p, p.as_str().len())));
        }
    }

    #[test]
    fn maximal_munch() {
        assert_eq!(Punct::match_prefix("+++b"), Some((Punct::PlusPlus, 2)));
        assert_eq!(Punct::match_prefix(">>=1"), Some((Punct::ShrAssign, 3)));
        assert_eq!(Punct::match_prefix(">>1"), Some((Punct::Shr, 2)));
        assert_eq!(Punct::match_prefix("->x"), Some((Punct::Arrow, 2)));
        assert_eq!(Punct::match_prefix("-->"), Some((Punct::MinusMinus, 2)));
        assert_eq!(Punct::match_prefix("...x"), Some((Punct::Ellipsis, 3)));
        assert_eq!(Punct::match_prefix("..x"), Some((Punct::Dot, 1)));
        assert_eq!(Punct::match_prefix("<<="), Some((Punct::ShlAssign, 3)));
        assert_eq!(Punct::match_prefix("##"), Some((Punct::HashHash, 2)));
    }

    #[test]
    fn non_punctuators() {
        for s in ["", "a", "1", "@", "$", "`", "\\", "\"", "'"] {
            assert_eq!(Punct::match_prefix(s), None, "{s:?}");
        }
    }

    #[test]
    fn assignment_operators_match_grammar() {
        let all: Vec<_> = Punct::ALL.iter().filter(|p| p.is_assignment()).collect();
        assert_eq!(all.len(), 11);
        assert!(Punct::Assign.is_assignment() && Punct::PipeAssign.is_assignment());
        assert!(!Punct::EqEq.is_assignment() && !Punct::Le.is_assignment());
    }
}
