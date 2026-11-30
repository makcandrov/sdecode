use std::{num::NonZero, ops::Deref};

use crate::{pp::UserDefinedItem, scope::Scope};
use proc_macro2::{Literal, TokenStream};
use quote::{quote, quote_spanned};
use syn::Ident;
use syn_solidity::{Expr, Spanned, Type};
use syn_solidity_eval::Evaluator;

pub fn get_sol_storage_type(
    sol_types: &TokenStream,
    sc: Option<&Scope<'_>>,
    ty: &Type,
) -> syn::Result<TokenStream> {
    let result = match ty {
        Type::Address(span, _payable) => quote_spanned! {*span=> #sol_types :: Address },
        Type::Bool(span) => quote_spanned! {*span=> #sol_types :: Bool },
        Type::String(span) => quote_spanned! {*span=> #sol_types :: String },
        Type::Bytes(span) => quote_spanned! {*span=> #sol_types :: Bytes },
        Type::FixedBytes(span, size) => {
            assert!(size.get() <= 32);
            let size = Literal::u16_unsuffixed(size.get());
            quote_spanned! {*span=> #sol_types :: FixedBytes<#size> }
        }
        Type::Int(span, size) => {
            let size = size.map_or(256, NonZero::get);
            assert!(size <= 256 && size % 8 == 0);
            let size = Literal::u16_unsuffixed(size);
            quote_spanned! {*span=> #sol_types :: Int<#size> }
        }
        Type::Uint(span, size) => {
            let size = size.map_or(256, NonZero::get);
            assert!(size <= 256 && size % 8 == 0);
            let size = Literal::u16_unsuffixed(size);
            quote_spanned! {*span=> #sol_types :: Uint<#size> }
        }
        Type::Array(array) => {
            let elem_ty = get_sol_storage_type(sol_types, sc, &array.ty)?;
            if let Some(size_expr) = &array.size {
                let mut evaluator = Evaluator::new(sc.copied());
                match evaluator.eval(size_expr) {
                    Ok(size) => {
                        let size = usize::try_from(size).map_err(|_| {
                            syn::Error::new(
                                size_expr.span(),
                                format!(
                                    "array length does not fit in usize ({size} > {})",
                                    usize::MAX
                                ),
                            )
                        })?;
                        let size = Literal::usize_unsuffixed(size);
                        quote_spanned! {array.span()=> #sol_types :: FixedArray<#elem_ty, #size> }
                    }
                    Err(err) => {
                        if sc.is_some() {
                            return Err(err.into());
                        } else {
                            if let Expr::Ident(ident) = &**size_expr {
                                quote_spanned! {array.span()=> #sol_types :: FixedArray<#elem_ty, #ident> }
                            } else {
                                return Err(syn::Error::new(array.span(), "expected literal"));
                            }
                        }
                    }
                }
            } else {
                quote_spanned! {array.span()=> #sol_types :: Array<#elem_ty> }
            }
        }
        Type::Tuple(tuple) => {
            return Err(syn::Error::new(
                tuple.span(),
                "tuples are not supported as storage types",
            ));
        }
        Type::Function(function) => quote_spanned! {function.span()=> #sol_types :: Function },
        Type::Mapping(mapping) => {
            let key_ty = get_sol_storage_type(sol_types, sc, &mapping.key)?;
            let value_ty = get_sol_storage_type(sol_types, sc, &mapping.value)?;
            quote_spanned! {mapping.span()=> #sol_types :: Mapping<#key_ty, #value_ty> }
        }
        Type::Custom(path) => {
            if let Some(sc) = sc {
                match sc.user_defined_item_path(path) {
                    Ok(item) => {
                        let path_prefix = if let Some(c) = item.scope.contract {
                            let p = c.mod_name().with_span(path.first().span());
                            quote! { #p :: }
                        } else {
                            TokenStream::new()
                        };

                        match &item.inner {
                            UserDefinedItem::Contract(_) => {
                                quote_spanned! {path.span()=> #sol_types :: Address }
                            }
                            UserDefinedItem::Struct(structure) => {
                                let ty = structure.rust_path();
                                quote_spanned! {path.span()=> #path_prefix #ty}
                            }
                            UserDefinedItem::Enum(enumm) => {
                                let ty = enumm.rust_path();
                                quote_spanned! {path.span()=> #path_prefix #ty}
                            }
                            UserDefinedItem::Udt(udt) => {
                                let ty = udt.rust_path();
                                quote_spanned! {path.span()=> #path_prefix #ty}
                            }
                            UserDefinedItem::Variable(_) => {
                                return Err(syn::Error::new(
                                    path.span(),
                                    "variable cannot be resolved as a storage type",
                                ));
                            }
                            UserDefinedItem::Error => {
                                return Err(syn::Error::new(
                                    path.span(),
                                    "error cannot be resolved as a storage type",
                                ));
                            }
                            UserDefinedItem::Event => {
                                return Err(syn::Error::new(
                                    path.span(),
                                    "event cannot be resolved as a storage type",
                                ));
                            }
                        }
                    }
                    Err(failed_ident) => {
                        return Err(syn::Error::new(failed_ident.span(), "item not found"));
                        // if path.len() > 1 {
                        //     return Err(syn::Error::new(failed_ident.span(), "item not found"));
                        // } else {
                        //     let custom_ty = sc.with_super_kw(path.last());
                        //     quote_spanned! {path.span()=> #custom_ty }
                        // }
                    }
                }
            } else {
                let path = path.deref();
                quote_spanned! {path.span()=> #path}
            }
        }
    };

    Ok(result)
}

pub fn get_default_rust_type(sc: &Scope<'_>, ty: &Type) -> syn::Result<TokenStream> {
    let alloy_primitives = sc.file.alloy_primitives();

    let result = match ty {
        Type::Address(span, _payable) => quote_spanned! {*span=> #alloy_primitives :: Address },
        Type::Bool(span) => quote_spanned! {*span=> bool },
        Type::String(span) => quote_spanned! {*span=> String },
        Type::Bytes(span) => quote_spanned! {*span=> #alloy_primitives :: Bytes },
        Type::FixedBytes(span, size) => {
            assert!(size.get() <= 32);
            let size = Literal::u16_unsuffixed(size.get());
            quote_spanned! {*span=> #alloy_primitives :: FixedBytes<#size> }
        }
        Type::Int(span, size) => {
            let size = size.map_or(256, NonZero::get);
            assert!(size <= 256 && size % 8 == 0);
            if is_primitive_int(size) {
                let ident = Ident::new(&format!("i{size}"), *span);
                quote_spanned! {*span=> #ident }
            } else {
                let ident = Ident::new(&format!("I{size}"), *span);
                quote_spanned! {*span=> #alloy_primitives ::aliases:: #ident }
            }
        }
        Type::Uint(span, size) => {
            let size = size.map_or(256, NonZero::get);
            assert!(size <= 256 && size % 8 == 0);
            if is_primitive_int(size) {
                let ident = Ident::new(&format!("u{size}"), *span);
                quote_spanned! {*span=> #ident }
            } else {
                let ident = Ident::new(&format!("U{size}"), *span);
                quote_spanned! {*span=> #alloy_primitives ::aliases:: #ident }
            }
        }
        Type::Array(array) => {
            let elem_ty = get_default_rust_type(sc, &array.ty)?;
            if let Some(size_expr) = &array.size {
                let mut evaluator = Evaluator::new(*sc);
                let size = evaluator.eval(size_expr)?;
                let size = usize::try_from(size).map_err(|_| {
                    syn::Error::new(
                        size_expr.span(),
                        format!(
                            "array length does not fit in usize ({size} > {})",
                            usize::MAX
                        ),
                    )
                })?;

                // Large fixed-size arrays can cause stack overflows when decoding
                if size <= 32 {
                    let size = Literal::usize_unsuffixed(size);
                    quote_spanned! {array.span()=> [#elem_ty; #size] }
                } else {
                    quote_spanned! {array.span()=> Vec<#elem_ty> }
                }
            } else {
                quote_spanned! {array.span()=> Vec<#elem_ty> }
            }
        }
        Type::Tuple(tuple) => {
            return Err(syn::Error::new(
                tuple.span(),
                "tuples are not supported as storage types",
            ));
        }
        Type::Function(function) => {
            quote_spanned! {function.span()=> #alloy_primitives :: Function }
        }
        Type::Mapping(mapping) => {
            let key_ty = get_default_rust_type(sc, &mapping.key)?;
            if matches!(*mapping.value, Type::Bool(_)) {
                quote_spanned! {mapping.span()=> ::std::collections::BTreeSet<#key_ty> }
            } else {
                let value_ty = get_default_rust_type(sc, &mapping.value)?;
                quote_spanned! {mapping.span()=> ::std::collections::BTreeMap<#key_ty, #value_ty> }
            }
        }
        Type::Custom(path) => match sc.user_defined_item_path(path) {
            Ok(item) => {
                let path_prefix = if let Some(c) = item.scope.contract {
                    let p = c.mod_name().with_span(path.first().span());
                    quote! { #p :: }
                } else {
                    TokenStream::new()
                };

                match &item.inner {
                    UserDefinedItem::Contract(_) => {
                        quote_spanned! {path.span()=> #alloy_primitives :: Address }
                    }
                    UserDefinedItem::Struct(structure) => {
                        let ty = structure.rust_path().with_span(path.last().span());
                        quote_spanned! {path.span()=> #path_prefix #ty}
                    }
                    UserDefinedItem::Enum(enumm) => {
                        let ty = enumm.rust_path().with_span(path.last().span());
                        quote_spanned! {path.span()=> #path_prefix #ty}
                    }
                    UserDefinedItem::Udt(udt) => {
                        let ty = udt.rust_path().with_span(path.last().span());
                        quote_spanned! {path.span()=> #path_prefix #ty}
                    }
                    UserDefinedItem::Variable(_) => {
                        return Err(syn::Error::new(
                            path.span(),
                            "variable cannot be resolved as a storage type",
                        ));
                    }

                    UserDefinedItem::Error => {
                        return Err(syn::Error::new(
                            path.span(),
                            "error cannot be resolved as a storage type",
                        ));
                    }
                    UserDefinedItem::Event => {
                        return Err(syn::Error::new(
                            path.span(),
                            "event cannot be resolved as a storage type",
                        ));
                    }
                }
            }
            Err(failed_ident) => {
                if path.len() > 1 {
                    return Err(syn::Error::new(failed_ident.span(), "item not found"));
                } else {
                    let custom_ty = path.last();
                    quote_spanned! {path.span()=> #custom_ty }
                }
            }
        },
    };

    Ok(result)
}

const fn is_primitive_int(size: u16) -> bool {
    matches!(size, 8 | 16 | 32 | 64 | 128)
}

pub fn is_mapping_key_type(_sc: &Scope<'_>, ty: &Type) -> syn::Result<bool> {
    let res = match ty {
        Type::Uint(..)
        | Type::Int(..)
        | Type::Bytes(_)
        | Type::String(_)
        | Type::FixedBytes(..)
        | Type::Bool(_)
        | Type::Address(..) => true,
        Type::Array(_) | Type::Tuple(_) | Type::Function(_) | Type::Mapping(_) => false,
        Type::Custom(path) => {
            return Err(syn::Error::new(
                path.span(),
                "the underlying type for a user defined value type has to be an elementary value type",
            ));
        }
    };
    Ok(res)
}
