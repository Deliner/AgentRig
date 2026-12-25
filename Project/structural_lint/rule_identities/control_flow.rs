use super::descriptor::{Descriptor, TEST_CODE};
use super::parameters::Parameters;
use super::severity::Level as Severity;
use serde::{Deserialize, Serialize};

// DECISION: D133
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ControlFlow {
    NamedIfCondition,
    NestingDepth,
    BranchBudget,
    BooleanExpression,
    UnlabeledExit,
    LengthSubtraction,
    VariantEquality,
    RangeChain,
    HiddenExit,
    StaleCheck,
    UnsyncedRename,
    VariantList,
    RepeatedClassification,
}
impl ControlFlow {
    pub(super) fn descriptor(self) -> &'static Descriptor {
        match self {
            Self::NamedIfCondition => &NAMEDIFCONDITION,
            Self::NestingDepth => &NESTINGDEPTH,
            Self::BranchBudget => &BRANCHBUDGET,
            Self::BooleanExpression => &BOOLEANEXPRESSION,
            Self::UnlabeledExit => &UNLABELEDEXIT,
            Self::LengthSubtraction => &LENGTHSUBTRACTION,
            Self::VariantEquality => &VARIANTEQUALITY,
            Self::RangeChain => &RANGECHAIN,
            Self::HiddenExit => &HIDDENEXIT,
            Self::StaleCheck => &STALECHECK,
            Self::UnsyncedRename => &UNSYNCEDRENAME,
            Self::VariantList => &VARIANTLIST,
            Self::RepeatedClassification => &REPEATEDCLASSIFICATION,
        }
    }
}
// DECISION: D156
#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Junctions {
    #[default]
    Mixed,
    Single,
}
impl Junctions {
    pub fn mixed(&self) -> bool {
        match self {
            Self::Mixed => true,
            Self::Single => false,
        }
    }
}
pub const MIXED_JUNCTIONS: &str = "one boolean expression joins conjunctions with disjunctions, and parentheses do not end it, so a reader must work out how its junctions nest; bind each conjunction or disjunction to a named value and combine the names with one junction";
// DECISION: D156
const VARIANTEQUALITY: Descriptor = Descriptor {
    default_id: "variant-equality",
    exclude: TEST_CODE,
    target: "file",
    metric: "every Rust == or != with an operand that is a path of two or more segments ending in an UpperCamelCase name, and every matches! whose pattern names such a path, outside test code",
    skill: "match-every-variant",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "comparing with one variant sends every variant added later to the other branch silently; match the enum exhaustively so the compiler names each new variant",
    },
    accepts_exception: true,
};
// DECISION: D156
const RANGECHAIN: Descriptor = Descriptor {
    default_id: "range-chain",
    exclude: TEST_CODE,
    target: "file",
    metric: "every Rust if and else-if chain of two or more conditions, and every match with two or more guards, comparing one token-equal expression with an integer literal by <, <=, > or >=, outside test code",
    skill: "match-the-ranges",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "a chain of comparisons hides a gap between bounds and a branch made unreachable by order; match on range patterns so the compiler checks coverage",
    },
    accepts_exception: true,
};
// DECISION: D189
const NAMEDIFCONDITION: Descriptor = Descriptor {
    default_id: "named-if-condition",
    exclude: &[],
    target: "file",
    metric: "one named value per boolean if condition; Rust if-let bindings excluded; named field paths accepted",
    skill: "name-if-condition",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "if condition must be one named value; give the branch reason a name",
    },
    accepts_exception: false,
};
const NESTINGDEPTH: Descriptor = Descriptor {
    default_id: "nesting-depth",
    exclude: &[],
    target: "file",
    metric: "deepest nested control-flow blocks in a function; if/match/loop/while/for add depth; Rust else-if and Python elif continue the same level; nested function and closure bodies are measured on their own",
    skill: "flatten-nesting",
    parameters: Parameters::Thresholds {
        warning: None,
        error: 4,
    },
    accepts_exception: false,
};
const BRANCHBUDGET: Descriptor = Descriptor {
    default_id: "branch-budget",
    exclude: &[],
    target: "file",
    metric: "decision points in a function: each if, else-if and ternary condition, and each match or case as one multi-way decision regardless of arms; nested function and closure bodies are measured on their own",
    skill: "reduce-branching",
    parameters: Parameters::Thresholds {
        warning: None,
        error: 5,
    },
    accepts_exception: false,
};
const BOOLEANEXPRESSION: Descriptor = Descriptor {
    default_id: "boolean-expression",
    exclude: &[],
    target: "file",
    metric: "operands of one Rust && and || or Python and and or expression anywhere in code: parentheses group operands without ending the expression, a let binding of a Rust let chain is not an operand, and a negation, comparison, call, closure or macro is one operand whose inner expressions are measured on their own; with junctions single, also every such expression that joins && with || or and with or, directly or inside parentheses, at error level",
    skill: "split-boolean-expression",
    parameters: Parameters::Thresholds {
        warning: None,
        error: 3,
    },
    accepts_exception: false,
};
const UNLABELEDEXIT: Descriptor = Descriptor {
    default_id: "unlabeled-exit",
    exclude: TEST_CODE,
    target: "file",
    metric: "every Rust break or continue without a label whose nearest loop lies inside another loop of the same function, closures and async blocks bounding both searches, outside test code",
    skill: "label-the-exit",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "an unlabeled break or continue in a nested loop acts on the innermost loop, which a reader or a later edit easily mistakes for the outer one; label the loop it targets and name the label in the exit",
    },
    accepts_exception: true,
};
const LENGTHSUBTRACTION: Descriptor = Descriptor {
    default_id: "length-subtraction",
    exclude: TEST_CODE,
    target: "file",
    metric: "every Rust binary subtraction whose left operand is a .len(), .count(), .count_ones() or .count_zeros() call without arguments, or a call whose only argument is such a call, outside test code",
    skill: "subtract-checked",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "subtracting from a length or a bit count underflows when the count is smaller, panicking in debug builds and wrapping to a huge index in release; use checked_sub or saturating_sub and handle the short case",
    },
    accepts_exception: true,
};
const HIDDENEXIT: Descriptor = Descriptor {
    default_id: "hidden-exit",
    exclude: TEST_CODE,
    target: "file",
    metric: "every return, ? and break or continue outside a loop of the same body in a Rust macro_rules! transcriber that parses as a function body once each $ and the delimiters, separator and operator of each $(..) repetition become spaces, outside a closure, nested fn or async block of that body, unless the macro name split at underscores has a part bail, ensure, require, return, try, break, continue, exit, throw, fail or propagate, outside test code, reported at the exit",
    skill: "expose-the-exit",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "a macro that returns, propagates with ? or breaks the caller's loop looks like an expression at the call site, so a reader or an agent does not see the exit; turn it into a function returning Result or Option and write the ? at the call site",
    },
    accepts_exception: true,
};
const STALECHECK: Descriptor = Descriptor {
    default_id: "stale-check",
    exclude: TEST_CODE,
    target: "file",
    metric: "every Rust exists, is_file or is_dir method call without arguments in an if condition, or in the value of a let of a plain name that the first later if of the same fn tests, whose absence branch, chosen by the negations of the check and the name, is missing or holds outside closures and nested fns no ?, Err(..) call, bail, ensure, panic, unreachable, todo or unimplemented macro and no file action, followed later in the same fn, closures included, in the presence branch or after the if when the absence branch holds a return, continue or break, by a call whose path has an fs segment before its name or ends in File::open or File::create, with an argument whose text equals the checked receiver once &, .as_path() and .clone() are removed from both, whose error leaves through ?, directly or after .await, .context(..), .with_context(..) or .map_err(..), outside test code, reported at the check",
    skill: "act-and-match-the-error",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "the path can appear, vanish or change its kind between the check and the action, so the action fails or is skipped where its own error would tell what happened; perform the action and match its error kind such as NotFound or AlreadyExists",
    },
    accepts_exception: true,
};
const UNSYNCEDRENAME: Descriptor = Descriptor {
    default_id: "unsynced-rename",
    exclude: TEST_CODE,
    target: "file",
    metric: "every Rust fs::rename call whose first argument is a path the same fn wrote before it through fs::write, the target of fs::copy, File::create, File::create_new, an OpenOptions chain that opens for writing or write, write_all or flush on a handle one of them returned, compared as text naming the same variables once &, .as_path() and .clone() are removed, not counting a write or a sync in another branch of the same if or match or in a block that leaves the fn or ends the turn of the loop or leaves the labelled block holding the rename, when one such write has no .sync_all() or .sync_data() call between it and the rename except on a handle of another path or in another branch than the write, outside test code, reported at the rename",
    skill: "sync-before-rename",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "the rename can reach the disk before the content, so a power loss leaves an empty or partial file under the final name; call sync_all on the written file before the rename",
    },
    accepts_exception: true,
};
const VARIANTLIST: Descriptor = Descriptor {
    default_id: "variant-list",
    exclude: TEST_CODE,
    target: "file",
    metric: "every Rust array literal, alone or under &, of three or more paths E::V, or Self::V inside an impl of E, where E is an enum declared in the same file and the paths name all of its unit variants in declaration order, outside test code, reported at the array",
    skill: "derive-the-variants",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "a hand-written list of every variant stays complete only until the enum gains one, and nothing reports the stale list; derive the list from the enum's declaration, with a derive that enumerates the variants or a macro that declares the enum and its list together",
    },
    accepts_exception: true,
};
// DECISION: D206
const REPEATEDCLASSIFICATION: Descriptor = Descriptor {
    default_id: "repeated-classification",
    exclude: &[],
    target: "file",
    metric: "every Rust match whose arms are unguarded, map paths E::V, alone or joined by |, to the literals true and false, both present, and name three or more paths, test code included, after the first such match with the same set of pairs of a path, as the last segment of E and V, and a result among the files the rule selects in path order and line order, where a match its exception lifts takes no part; the finding names that first match",
    skill: "classify-in-the-enum",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "the same classification of enum variants into true and false is written in more than one place, so a new variant or a changed answer must be found and fixed at each copy; move the classification into a method of the enum and call it in every place",
    },
    accepts_exception: true,
};
