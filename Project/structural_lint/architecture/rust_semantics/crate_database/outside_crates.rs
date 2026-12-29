use super::{
    crate_graph::{Dependency, Described, Graph, Names, SourceText},
    outside_names::WrittenNames,
};
use anyhow::Result;
use base_db::{CrateBuilderId, CrateOrigin, LangCrateOrigin, TargetKind, VfsPath};
use cfg::CfgOptions;
use intern::Symbol;
use span::Edition;

const REST_OF_THE_LANGUAGE: [Library; 2] = [
    Library {
        name: "alloc",
        origin: LangCrateOrigin::Alloc,
        names: Names::Alone,
    },
    Library {
        name: "std",
        origin: LangCrateOrigin::Std,
        names: Names::WithPrelude,
    },
];
const SAME_AS_CORE: &str = "#![no_std]\npub use core::*;\n";

struct Library {
    name: &'static str,
    origin: LangCrateOrigin,
    names: Names,
}

pub(super) fn outside_crates<'n>(
    graph: &mut Graph,
    written: &'n WrittenNames,
) -> Result<Vec<Dependency<'n>>> {
    let origin = CrateOrigin::Lang(LangCrateOrigin::Core);
    let core = Dependency {
        name: "core",
        id: stand_in(graph, "core", written.standard(), origin),
        names: Names::WithPrelude,
    };
    let mut made = vec![core.clone()];
    for library in REST_OF_THE_LANGUAGE {
        let Library {
            name,
            origin,
            names,
        } = library;
        let origin = CrateOrigin::Lang(origin);
        let id = stand_in(graph, name, SAME_AS_CORE.to_owned(), origin);
        graph.depend(id, &core)?;
        made.push(Dependency { name, id, names });
    }
    for (name, text) in written.others() {
        let origin = CrateOrigin::Library {
            repo: None,
            name: Symbol::intern(name),
        };
        let id = stand_in(graph, name, text, origin);
        let names = Names::Alone;
        made.push(Dependency { name, id, names });
    }
    Ok(made)
}

fn stand_in(graph: &mut Graph, name: &str, text: String, origin: CrateOrigin) -> CrateBuilderId {
    let path = VfsPath::new_virtual_path(format!("/outside/{name}/lib.rs"));
    let paths = vec![path];
    let root = graph.stand_in(SourceText { paths, text });
    graph.add(Described {
        name,
        root,
        edition: Edition::Edition2024,
        cfg: CfgOptions::default(),
        origin,
        target: TargetKind::Lib {
            is_proc_macro: false,
        },
    })
}
