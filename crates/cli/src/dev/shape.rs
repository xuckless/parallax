//! What a hot patch can't change in a running app: the shape of its data. The app's values were made by the old code, and a
//! patch that reads them with another layout reads garbage; nothing in subsecond or GPUI notices. So the dev loop compares
//! each saved file with the one before and starts the app again where a type or a static differs.

use std::collections::BTreeMap;

use quote::ToTokens as _;
use syn::{Fields, Item};

/// The first type or static that differs between two versions of a file; `None`: a patch will do. One that is new or gone is
/// no difference: no value of it is alive, or no code reads it. A file that does not parse has none: the compiler
/// will say what is wrong.
pub fn changed(before: &str, after: &str) -> Option<String> {
    let (before, after) = (shapes(before)?, shapes(after)?);
    before
        .into_iter()
        .find(|(name, shape)| after.get(name).is_some_and(|after| after != shape))
        .map(|(name, _)| name)
}

/// Name → shape, comments and spacing left out.
fn shapes(source: &str) -> Option<BTreeMap<String, String>> {
    let mut found = BTreeMap::new();
    collect(syn::parse_file(source).ok()?.items, "", &mut found);
    Some(found)
}

fn collect(items: Vec<Item>, inside: &str, found: &mut BTreeMap<String, String>) {
    for item in items {
        let (name, shape) = match item {
            Item::Mod(module) => {
                let inside = format!("{inside}{}::", module.ident);
                if let Some((_, items)) = module.content {
                    collect(items, &inside, found);
                }
                continue;
            }
            Item::Struct(mut item) => {
                item.attrs.retain(is_layout);
                strip(&mut item.fields);
                (item.ident.to_string(), item.to_token_stream())
            }
            Item::Enum(mut item) => {
                item.attrs.retain(is_layout);
                for variant in &mut item.variants {
                    variant.attrs.retain(is_layout);
                    strip(&mut variant.fields);
                }
                (item.ident.to_string(), item.to_token_stream())
            }
            Item::Union(mut item) => {
                item.attrs.retain(is_layout);
                (item.ident.to_string(), item.to_token_stream())
            }
            Item::Type(mut item) => {
                item.attrs.clear();
                (item.ident.to_string(), item.to_token_stream())
            }
            Item::Static(mut item) => {
                item.attrs.clear();
                (item.ident.to_string(), item.to_token_stream())
            }
            // A trait's methods are the rows of the tables its objects carry.
            Item::Trait(mut item) => {
                item.attrs.clear();
                for part in &mut item.items {
                    if let syn::TraitItem::Fn(method) = part {
                        method.attrs.retain(is_layout);
                        method.default = None;
                    }
                }
                (item.ident.to_string(), item.to_token_stream())
            }
            Item::Macro(item) if item.mac.path.is_ident("thread_local") => {
                ("thread_local!".to_owned(), item.to_token_stream())
            }
            _ => continue,
        };
        // Several of one name (`cfg` twins, two `thread_local!`s) count as one.
        *found.entry(format!("{inside}{name}")).or_default() += &shape.to_string();
    }
}

/// Whether an attribute can move a type's fields.
fn is_layout(attribute: &syn::Attribute) -> bool {
    attribute.path().is_ident("repr") || attribute.path().is_ident("cfg")
}

fn strip(fields: &mut Fields) {
    for field in fields {
        field.attrs.retain(is_layout);
    }
}
