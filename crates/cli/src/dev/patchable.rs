//! Which files dx can patch. It compiles again the bin of the app's own package and never that package's library
//! (0.7.10: `workspace_hotpatch_replay_order` leaves the package out), yet says "Hot-patching" all the same. So a file counts
//! only when the bin's own modules reach it: `mod app;` in main.rs, not `my_app::launch`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use syn::{Expr, ExprLit, Item, Lit, Meta};

/// `main` and every module file it declares, through all of them.
pub fn files(main: &Path) -> BTreeSet<PathBuf> {
    let mut found = BTreeSet::new();
    if let Some(folder) = main.parent() {
        visit(main, folder, &mut found);
    }
    found
}

/// `folder`: where the modules `file` declares are.
fn visit(file: &Path, folder: &Path, found: &mut BTreeSet<PathBuf>) {
    let Ok(source) = std::fs::read_to_string(file) else {
        return;
    };
    if !found.insert(file.to_path_buf()) {
        return;
    }
    // One that does not parse declares nothing now; the compiler says why.
    if let Ok(parsed) = syn::parse_file(&source) {
        declared(parsed.items, file, folder, found);
    }
}

fn declared(items: Vec<Item>, file: &Path, folder: &Path, found: &mut BTreeSet<PathBuf>) {
    for item in items {
        let Item::Mod(module) = item else { continue };
        let name = module.ident.to_string();
        let inside = folder.join(&name);
        if let Some((_, items)) = module.content {
            declared(items, file, &inside, found);
            continue;
        }
        let named = module
            .attrs
            .iter()
            .find_map(|attribute| match &attribute.meta {
                Meta::NameValue(meta) if meta.path.is_ident("path") => match &meta.value {
                    Expr::Lit(ExprLit {
                        lit: Lit::Str(path),
                        ..
                    }) => Some(file.parent()?.join(path.value())),
                    _ => None,
                },
                _ => None,
            });
        match named {
            // Such a file's own modules are beside it.
            Some(file) => {
                if let Some(folder) = file.parent() {
                    visit(&file, folder, found);
                }
            }
            None => {
                visit(&folder.join(format!("{name}.rs")), &inside, found);
                visit(&inside.join("mod.rs"), &inside, found);
            }
        }
    }
}
