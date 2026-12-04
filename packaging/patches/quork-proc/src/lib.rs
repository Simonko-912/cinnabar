//! bevy-horizon side: the `ListVariants` derive with the same shape quork-proc gives,
//! minus the crate-name lookup (the trait path is written in full; every caller in this
//! tree depends on quork by that name).

use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, Data, DeriveInput, Fields};

#[proc_macro_derive(ListVariants)]
pub fn derive_list_variants(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let ident = &input.ident;

    let variants = match &input.data {
        Data::Enum(data) => &data.variants,
        _ => {
            return syn::Error::new_spanned(ident, "ListVariants can only be derived on an enum")
                .to_compile_error()
                .into();
        }
    };

    let mut errs = Vec::new();
    let exprs: Vec<_> = variants
        .iter()
        .map(|var| {
            if !matches!(var.fields, Fields::Unit) {
                errs.push(syn::Error::new_spanned(
                    &var.ident,
                    "variants cannot have fields",
                ));
            }
            let vi = &var.ident;
            quote! { #ident::#vi }
        })
        .collect();

    if let Some(err) = errs.first() {
        return err.to_compile_error().into();
    }

    let n = exprs.len();
    let out = quote! {
        impl quork::traits::list::ListVariants<#n> for #ident {
            const VARIANTS: [Self; #n] = [#(#exprs,)*];
        }
    };
    out.into()
}
