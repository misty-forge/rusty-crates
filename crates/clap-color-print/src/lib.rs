#![doc = include_str!("../README.md")]

use proc_macro::TokenStream;
use quote::quote;
use syn::punctuated::Punctuated;
use syn::{
    Attribute, Data, DeriveInput, Expr, Field, Fields, Lit, Meta, Token, parse_macro_input,
    parse_quote,
};

/// Generates styled clap argument help from field doc comments containing `</>`.
///
/// Apply this attribute before the clap derive so it can inspect the generated
/// help attributes.
#[proc_macro_attribute]
pub fn styled_help(args: TokenStream, item: TokenStream) -> TokenStream {
    parse_macro_input!(args as syn::parse::Nothing);
    let mut input = parse_macro_input!(item as DeriveInput);

    if let Data::Struct(data) = &mut input.data {
        if let Fields::Named(fields) = &mut data.fields {
            for field in &mut fields.named {
                style_field(field);
            }
        }
    }

    quote!(#input).into()
}

fn style_field(field: &mut Field) {
    if field.attrs.iter().any(preserves_clap_help) {
        return;
    }

    let lines: Vec<_> = field.attrs.iter().filter_map(doc_text).collect();
    if !lines.iter().any(|line| line.contains("</>")) {
        return;
    }

    let long_help = lines.join("\n");
    let (summary, _) = long_help.split_once("\n\n").unwrap_or((&long_help, ""));
    let short_help = summary.strip_suffix('.').unwrap_or(summary);

    field.attrs.push(parse_quote! {
        #[arg(help = ::color_print::cstr!(#short_help), long_help = ::color_print::cstr!(#long_help))]
    });
}

fn preserves_clap_help(attr: &Attribute) -> bool {
    if attr.path().is_ident("command") || attr.path().is_ident("group") {
        return true;
    }

    let Meta::List(list) = &attr.meta else {
        return false;
    };
    if !list.path.is_ident("arg") && !list.path.is_ident("clap") {
        return false;
    }

    let Ok(options) = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated) else {
        return true;
    };
    options.iter().any(|option| {
        [
            "help",
            "long_help",
            "skip",
            "flatten",
            "subcommand",
            "from_global",
            "verbatim_doc_comment",
        ]
        .iter()
        .any(|name| option.path().is_ident(name))
    })
}

fn doc_text(attr: &Attribute) -> Option<String> {
    let Meta::NameValue(meta) = &attr.meta else {
        return None;
    };
    if !meta.path.is_ident("doc") {
        return None;
    }

    let Expr::Lit(expr) = &meta.value else {
        return None;
    };
    let Lit::Str(literal) = &expr.lit else {
        return None;
    };
    let text = literal.value();
    let mut lines = text.lines().map(str::trim);
    let first_line = lines.next().unwrap_or_default();
    // Strip conventional margins only when the compiler identifies the literal
    // as a source block comment. Preserve stars when source text is unavailable.
    let has_margin = literal
        .span()
        .source_text()
        .is_some_and(|source| source.starts_with("/**"))
        && lines
            .clone()
            .all(|line| line.is_empty() || line == "*" || line.starts_with("* "));
    let mut normalized = String::from(first_line);
    for line in lines {
        let line = if has_margin {
            line.strip_prefix('*').unwrap_or(line).trim_start()
        } else {
            line
        };
        normalized.push('\n');
        normalized.push_str(line);
    }
    Some(normalized.trim().to_owned())
}
