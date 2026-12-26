use super::module_tree::normalize;
use super::name_query::{Asker, Binding, Kind, Located, Query, Wanted};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::RustMacro;
use crate::structural_lint::architecture::resolution::resolved::Resolved;
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

impl Rust<'_> {
    pub(super) fn validate_expansions(&self) -> Result<()> {
        for file in self.files.keys().chain(self.included.keys()) {
            for reference in &self.sources[file].items {
                let expansion = reference.target.expansion();
                if expansion {
                    self.resolve(file, &reference.target)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn derive_result(&self, path: &str, scope: &[String]) -> Result<Resolved> {
        let origin = self.macro_origin(path, scope)?;
        self.require_external_macro(&origin)?;
        let known = origin.split_once("::").is_some_and(|(namespace, name)| {
            let standard_derive = matches!(namespace, "std" | "core") && derive(name);
            let serde_derive = namespace == "serde" && matches!(name, "Serialize" | "Deserialize");
            standard_derive || serde_derive
        });
        ensure!(known, "Rust derive expansion is not analyzed: {origin}");
        Ok(Resolved {
            files: BTreeSet::new(),
            initializers: BTreeSet::new(),
            external: Some(origin),
        })
    }

    // DECISION: D136
    pub(super) fn macro_result(
        &self,
        source: &Path,
        base: &[String],
        call: &RustMacro,
    ) -> Result<Resolved> {
        let scope = [base, &call.scope].concat();
        if let Some(file) = self.local_macro(&scope, &call.path) {
            return Ok(Resolved {
                files: BTreeSet::from([file.to_path_buf()]),
                initializers: BTreeSet::new(),
                external: None,
            });
        }
        let origin = self.macro_origin(&call.path, &scope)?;
        self.require_external_macro(&origin)?;
        let resource = matches!(
            origin.as_str(),
            "std::include_str" | "core::include_str" | "std::include_bytes" | "core::include_bytes"
        );
        let files = if resource {
            let literal = call
                .literal
                .as_ref()
                .context("resource macro needs one static unescaped string literal")?;
            let parent = source.parent().context("resource source has no parent")?;
            let target = normalize(&parent.join(literal))?;
            BTreeSet::from([target])
        } else {
            BTreeSet::new()
        };
        Ok(Resolved {
            files,
            initializers: BTreeSet::new(),
            external: Some(origin),
        })
    }

    // DECISION: D136
    fn local_macro(&self, scope: &[String], name: &str) -> Option<&Path> {
        let qualified = name.contains("::");
        if qualified {
            return None;
        }
        (0..=scope.len()).rev().find_map(|depth| {
            let mut key = scope[..depth].to_vec();
            key.push(name.into());
            self.macros.get(&key).map(PathBuf::as_path)
        })
    }

    fn require_external_macro(&self, origin: &str) -> Result<()> {
        let namespace = origin.split("::").next().unwrap_or(origin);
        ensure!(
            !self.local.contains(namespace),
            "local crate macro expansion is not analyzed: {origin}"
        );
        Ok(())
    }

    fn macro_origin(&self, path: &str, scope: &[String]) -> Result<String> {
        let module = self
            .modules
            .get(scope)
            .context("Rust module scope is unresolved")?;
        let asker = || Asker::File(&module.file);
        let kind = Kind::Container;
        let binding = Binding {
            module: scope,
            name: path,
            kind,
        };
        let builtin = standard(path) || derive(path);
        // DECISION: D136
        let prelude = builtin
            && !self.imports.contains_key(&binding.key())
            && self.unbrought(binding, asker())?;
        if prelude {
            return Ok(format!("std::{path}"));
        }
        match self.located(Wanted::only(path, kind), scope, asker())? {
            Located::External(origin) => Ok(origin),
            Located::Module(_) if builtin => Ok(format!("std::{path}")),
            Located::Module(_) | Located::Item(_) => {
                bail!("Rust local macro expansion is not analyzed: {path}")
            }
        }
    }

    // DECISION: D136
    fn unbrought(&self, binding: Binding<'_>, asker: Asker<'_>) -> Result<bool> {
        let mut query = Query::new(asker);
        let found = query.within(binding.module, |query| self.brought(binding, query))?;
        Ok(found.is_none() && query.failure.is_none())
    }
}

fn derive(name: &str) -> bool {
    matches!(
        name,
        "Clone" | "Copy" | "Debug" | "Default" | "Eq" | "Hash" | "Ord" | "PartialEq" | "PartialOrd"
    )
}

fn standard(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "assert_eq"
            | "assert_ne"
            | "debug_assert"
            | "debug_assert_eq"
            | "debug_assert_ne"
            | "format"
            | "format_args"
            | "print"
            | "println"
            | "eprint"
            | "eprintln"
            | "write"
            | "writeln"
            | "vec"
            | "matches"
            | "panic"
            | "unreachable"
            | "todo"
            | "unimplemented"
            | "cfg"
            | "env"
            | "option_env"
            | "include_str"
            | "include_bytes"
            | "column"
            | "compile_error"
            | "concat"
            | "dbg"
            | "file"
            | "line"
            | "module_path"
            | "stringify"
            | "thread_local"
    )
}
