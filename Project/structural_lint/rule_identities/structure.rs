use super::descriptor::{Descriptor, TEST_CODE};
use super::parameters::Parameters;
use super::severity::Level as Severity;
use serde::{Deserialize, Serialize};

// DECISION: D133
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Structure {
    NonblankLines,
    LineWidth,
    ForbiddenFile,
    ProgramLanguage,
    DirectoryEntries,
    DumpName,
    FunctionLines,
    EmbeddedText,
    DirectoryArchitecture,
    TestPlacement,
    SameText,
    TestInCodeFile,
    FileCycle,
    EntryUse,
    EntryBypass,
    EntryCode,
    ProgramRoot,
    TestsInProduct,
    UnopenedPub,
}
impl Structure {
    pub(super) fn descriptor(self) -> &'static Descriptor {
        match self {
            Self::NonblankLines => &NONBLANKLINES,
            Self::LineWidth => &LINEWIDTH,
            Self::ForbiddenFile => &FORBIDDENFILE,
            Self::ProgramLanguage => &PROGRAMLANGUAGE,
            Self::DirectoryEntries => &DIRECTORYENTRIES,
            Self::DumpName => &DUMPNAME,
            Self::FunctionLines => &FUNCTIONLINES,
            Self::EmbeddedText => &EMBEDDEDTEXT,
            Self::DirectoryArchitecture => &DIRECTORYARCHITECTURE,
            Self::TestPlacement => &TESTPLACEMENT,
            Self::SameText => &SAMETEXT,
            Self::TestInCodeFile => &TESTINCODEFILE,
            Self::FileCycle => &FILECYCLE,
            Self::EntryUse => &ENTRYUSE,
            Self::EntryBypass => &ENTRYBYPASS,
            Self::EntryCode => &ENTRYCODE,
            Self::ProgramRoot => &PROGRAMROOT,
            Self::TestsInProduct => &TESTSINPRODUCT,
            Self::UnopenedPub => &UNOPENEDPUB,
        }
    }
}
const NONBLANKLINES: Descriptor = Descriptor {
    default_id: "file-size",
    exclude: &["**/Cargo.lock", "**/package-lock.json", "**/uv.lock"],
    target: "file",
    metric: "nonempty lines, including comments; non-UTF-8 files skipped",
    skill: "refactor-large-file",
    parameters: Parameters::Thresholds {
        warning: Some(300),
        error: 500,
    },
    accepts_exception: false,
};
const LINEWIDTH: Descriptor = Descriptor {
    default_id: "line-width",
    exclude: &[],
    target: "file",
    metric: "characters per line, one finding per line over a threshold; non-UTF-8 files skipped",
    skill: "condense-markdown",
    parameters: Parameters::Thresholds {
        warning: None,
        error: 120,
    },
    accepts_exception: false,
};
const FORBIDDENFILE: Descriptor = Descriptor {
    default_id: "forbidden-file",
    exclude: &[],
    target: "file",
    metric: "every selected file is a finding, regardless of content",
    skill: "condense-markdown",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "file is not allowed here; move needed content to its owner and delete the file",
    },
    accepts_exception: false,
};
// DECISION: D198
const PROGRAMLANGUAGE: Descriptor = Descriptor {
    default_id: "program-language",
    exclude: &[],
    target: "file",
    metric: "a file whose extension, or for a file without one the interpreter of its #! line, names a known program language outside allowed_languages",
    skill: "rewrite-in-allowed-language",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "a program in a language the project does not allow escapes its language rules; rewrite it in an allowed language",
    },
    accepts_exception: false,
};
const DIRECTORYENTRIES: Descriptor = Descriptor {
    default_id: "directory-size",
    exclude: &[],
    target: "directory",
    metric: "immediate child names in the selected inventory, except the architecture.yaml contract",
    skill: "refactor-large-directory",
    parameters: Parameters::Thresholds {
        warning: Some(10),
        error: 15,
    },
    accepts_exception: false,
};
const DUMPNAME: Descriptor = Descriptor {
    default_id: "dump-name",
    exclude: &[],
    target: "directory",
    metric: "a directory whose name is a generic dumping ground: utils, helpers, misc, common or shared",
    skill: "refactor-large-directory",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "a directory named for a generic dumping ground hides mixed responsibilities; name it for what it owns or distribute its contents to cohesive owners",
    },
    accepts_exception: false,
};
// DECISION: D189
const FUNCTIONLINES: Descriptor = Descriptor {
    default_id: "function-lines",
    exclude: &[],
    target: "file",
    metric: "nonblank lines from signature through body, including comments; declarations without body excluded",
    skill: "refactor-long-function",
    parameters: Parameters::Thresholds {
        warning: None,
        error: 40,
    },
    accepts_exception: false,
};
const EMBEDDEDTEXT: Descriptor = Descriptor {
    default_id: "embedded-text",
    exclude: TEST_CODE,
    target: "file",
    metric: "lines spanned by one Rust string literal, plain, raw or byte, including one inside macro arguments, outside test code",
    skill: "extract-embedded-text",
    parameters: Parameters::Thresholds {
        warning: None,
        error: 20,
    },
    accepts_exception: false,
};
const DIRECTORYARCHITECTURE: Descriptor = Descriptor {
    default_id: "architecture",
    exclude: &[],
    target: "directory",
    metric: "architecture.yaml inventories and directory cycles in resolved source dependencies; incomplete analysis is a finding",
    skill: "refactor-large-directory",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "architecture contract is violated",
    },
    accepts_exception: false,
};
const TESTPLACEMENT: Descriptor = Descriptor {
    default_id: "test-placement",
    exclude: TEST_CODE,
    target: "file",
    metric: "every Rust file module declared under #[cfg(test)] or inside a test-only module outside a tests directory, at its declaration line, and every Rust tests.rs file or Python test_*.py or *_test.py file outside a tests directory, at line 1",
    skill: "relocate-tests",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "test code outside a tests/ directory is measured as production code by every other rule; move it into the tests/ directory of the code it tests",
    },
    accepts_exception: false,
};
const TESTINCODEFILE: Descriptor = Descriptor {
    default_id: "test-in-code-file",
    exclude: TEST_CODE,
    target: "file",
    metric: "every outermost Rust item under #[cfg(test)], including all(test, ..), or under #[test] in a file outside a tests directory, at the item's line, except a module declaration without a body in mod.rs, lib.rs or main.rs",
    skill: "move-test-code-out",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "test code in a code file reaches the file's private items; move it into the tests/ directory of this directory, declare it in the entry mod.rs or lib.rs and test only what the file opens to its directory",
    },
    accepts_exception: false,
};
// DECISION: D225
const FILECYCLE: Descriptor = Descriptor {
    default_id: "file-cycle",
    exclude: &[],
    target: "directory",
    metric: "every cycle of uses among the files of one selected directory in the dependencies an enabled directory-architecture rule resolves, test code included, at its closing use; module declarations and the entry mod.rs, lib.rs, main.rs or __init__.py take no part",
    skill: "break-file-cycle",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "files of one directory that use each other in a cycle cannot be read, changed or tested one at a time; break the cycle",
    },
    accepts_exception: false,
};
// DECISION: D227
const ENTRYUSE: Descriptor = Descriptor {
    default_id: "entry-use",
    exclude: &[],
    target: "directory",
    metric: "every use, outside test code, of the entry mod.rs, lib.rs, main.rs or __init__.py of the using file's directory or a directory above, in the dependencies an enabled directory-architecture rule resolves; a reexport in the entry counts as its use, while module declarations and the packages a Python import initializes on its way do not",
    skill: "move-out-of-entry",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "a directory entry is its table of contents, so its own code uses the file that owns an item; move an item the entry defines into a file named by its meaning",
    },
    accepts_exception: false,
};
const ENTRYBYPASS: Descriptor = Descriptor {
    default_id: "entry-bypass",
    exclude: &[],
    target: "directory",
    metric: "every use, test code included, of a Rust or Python source inside a directory that does not contain the using file, unless the source is the entry mod.rs, lib.rs, main.rs or __init__.py of the topmost such directory; a directory whose only code of its own is a mod.rs of submodule declarations is open, so each of its subdirectories is entered through its own entry",
    skill: "go-through-entry",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "another directory is used only through its entry, so its inside can be rebuilt without editing consumers or their tests",
    },
    accepts_exception: false,
};
const ENTRYCODE: Descriptor = Descriptor {
    default_id: "entry-code",
    exclude: TEST_CODE,
    target: "file",
    metric: "every item of a Rust entry mod.rs or lib.rs outside a tests directory, at its line, other than a module declaration without a body, a use, an attribute, documentation or a comment, except a function under #[proc_macro], #[proc_macro_derive] or #[proc_macro_attribute] in lib.rs, where the compiler requires it",
    skill: "move-out-of-entry",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "a directory entry is only its table of contents: module declarations and use lines; move this item into a file named by its meaning",
    },
    accepts_exception: false,
};
const PROGRAMROOT: Descriptor = Descriptor {
    default_id: "program-root",
    exclude: TEST_CODE,
    target: "file",
    metric: "every selected Cargo.toml whose package builds a program and has no lib.rs, and every module a root file of its programs declares, at the declaration's line in that file",
    skill: "move-into-lib-rs",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "a program root only starts the program; declare the crate's modules in lib.rs and use them through the crate",
    },
    accepts_exception: false,
};
const TESTSINPRODUCT: Descriptor = Descriptor {
    default_id: "tests-in-product",
    exclude: TEST_CODE,
    target: "file",
    metric: "every Rust module in a tests directory, by its name, its #[path] or a module around it, declared without a condition that holds only in the test build, such as #[cfg(test)] or #[cfg(all(test, ..))], at its line",
    skill: "gate-the-tests",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "a tests directory compiled into the product lets working code call code written for tests; declare it under #[cfg(test)]",
    },
    accepts_exception: false,
};
// DECISION: D225
const UNOPENEDPUB: Descriptor = Descriptor {
    default_id: "unopened-pub",
    exclude: TEST_CODE,
    target: "file",
    metric: "every pub function, type, trait, constant or static at the top level of a Rust file whose directory has an entry mod.rs or lib.rs in the same crate, unless that entry opens it with pub use, by name, group, new name or glob; and every pub(in path), at its line; the modules come from an enabled directory-architecture rule, and pub mod opens nothing",
    skill: "narrow-visibility",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "pub says that an item is the API of its directory, and the entry does not offer it; write pub(super) or no modifier",
    },
    accepts_exception: false,
};
// DECISION: D195
const SAMETEXT: Descriptor = Descriptor {
    default_id: "same-text",
    exclude: &[],
    target: "file",
    metric: "every selected file whose bytes differ from the first selected file in path order",
    skill: "condense-markdown",
    parameters: Parameters::Level {
        default: Severity::Error,
        violation: "the files this rule selects must carry one text; merge the intended edits into one text and write it to each of them",
    },
    accepts_exception: false,
};
