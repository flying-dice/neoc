//! `#[object] impl T { ... }`: `&self` fns are `:` methods, `#[get]` fns are read-only fields, a `#[to_string]` fn is `tostring(x)`, fns without
//! `self` are statics (constructors), `async fn` yields the script while it waits.

use proc_macro2::TokenStream;
use syn::ext::IdentExt;
use quote::quote;
use syn::{ImplItem, ItemImpl, LitStr, Type, Visibility};

use crate::attrs::{doc_expr, doc_lines, take_host_hint};
use crate::function::{self, Receiver};

pub fn expand(args: TokenStream, mut block: ItemImpl) -> syn::Result<TokenStream> {
    let mut module: Option<String> = None;
    if !args.is_empty() {
        let parser = syn::meta::parser(|meta| {
            if meta.path.is_ident("module") {
                let lit: LitStr = meta.value()?.parse()?;
                module = Some(lit.value());
                Ok(())
            } else {
                Err(meta.error("expected `module = \"...\"`"))
            }
        });
        syn::parse::Parser::parse2(parser, args)?;
    }
    let self_ty = (*block.self_ty).clone();
    let short = match &self_ty {
        Type::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()).unwrap_or_default(),
        other => return Err(syn::Error::new_spanned(other, "`#[object]` goes on `impl SomeType`")),
    };
    // The name its declaration has (`std_time_Duration`, `neoc_time_Duration`): `typeof(x)` returns a userdata's
    // `__type`. Worked out by the one function that names types, when the metatable is made.
    let module_arg = match &module {
        Some(m) => quote!(::core::option::Option::Some(#m)),
        None => quote!(::core::option::Option::None),
    };
    let type_name = quote!(::mlua_ir::ir::qualified_name(#module_arg, #short));
    let base = match &module {
        Some(m) => format!("{m}.{short}"),
        None => short.clone(),
    };

    let mut fields_ir = Vec::new();
    let mut fields_install = Vec::new();
    let mut methods_ir = Vec::new();
    let mut methods_install = Vec::new();
    let mut to_string_install = Vec::new();
    let mut index_install = Vec::new();
    let mut statics_ir = Vec::new();
    let mut statics_install = Vec::new();
    let (mut shared_methods_ir, mut shared_statics_ir) = (Vec::new(), Vec::new());

    for item in &mut block.items {
        let ImplItem::Fn(f) = item else { continue };
        let is_getter = f.attrs.iter().any(|a| a.path().is_ident("get"));
        let is_to_string = f.attrs.iter().any(|a| a.path().is_ident("to_string"));
        f.attrs.retain(|a| !a.path().is_ident("get") && !a.path().is_ident("to_string"));
        if !matches!(f.vis, Visibility::Public(_)) {
            continue;
        }
        let hint = take_host_hint(&mut f.attrs)?;
        let ident = f.sig.ident.clone();
        let name = ident.unraw().to_string();
        let qualified = format!("{short}.{name}");
        let doc = doc_expr(&f.attrs);
        if let Some(at) = f.attrs.iter().position(|a| a.path().is_ident("shared")) {
            let attr = f.attrs.remove(at);
            let (describe, install) = shared(&attr, &f.sig, &self_ty, module.as_deref(), short.as_str(), &base)?;
            if f.sig.receiver().is_some() {
                shared_methods_ir.push(describe);
                index_install.push(install);
            } else {
                shared_statics_ir.push(describe);
                statics_install.push(install);
            }
            continue;
        }
        let (receiver, sig) = function::read(&f.sig)?;
        match receiver {
            Receiver::Ref if is_to_string => {
                if !sig.params.is_empty() || sig.is_async || !matches!(&sig.ret, Type::Path(p) if p.path.is_ident("String")) {
                    return Err(syn::Error::new_spanned(&f.sig, "a `#[to_string]` method takes only `&self`, is not async, and returns `String`"));
                }
                let op = format!("{base}:{name}");
                to_string_install.push(quote! {
                    fields.add_meta_field_with("__tostring", |lua: &::mlua_ir::__private::mlua::Lua| {
                        ::mlua_ir::__private::function(lua, |__lua, __this: ::mlua_ir::__private::mlua::Value| {
                            let __this = ::mlua_ir::__private::this::<Self>(__lua, ::core::option::Option::Some(__this), #qualified)?;
                            ::mlua_ir::IntoLuaRet::into_lua_ret(__this.#ident(), __lua, #op)
                        })
                    });
                });
            }
            Receiver::Ref if is_getter => {
                if !sig.params.is_empty() || sig.is_async {
                    return Err(syn::Error::new_spanned(&f.sig, "a `#[get]` field takes only `&self` and is not async"));
                }
                let ret = &sig.ret;
                let op = format!("{base}.{name}");
                fields_ir.push(quote! {
                    ::mlua_ir::ir::Field {
                        name: #name.to_owned(),
                        doc: #doc,
                        ty: <#ret as ::mlua_ir::Shape>::shape(reg),
                        default: ::core::option::Option::None,
                        readonly: true,
                    }
                });
                fields_install.push(quote! {
                    fields.add_field_method_get(#name, |__lua, this| ::mlua_ir::IntoLuaRet::into_lua_ret(this.#ident(), __lua, #op));
                });
            }
            Receiver::Ref | Receiver::Mut => {
                let op = format!("{base}:{name}");
                methods_ir.push(function::told(&name, &doc_lines(&f.attrs), &sig));
                let mutable = matches!(receiver, Receiver::Mut);
                methods_install.push(if sig.is_async {
                    if mutable {
                        return Err(syn::Error::new_spanned(&f.sig, "an async method takes `&self`"));
                    }
                    let (read, args) = function::read_args(&sig, &op, &quote!(&__lua));
                    let info = function::call_info(module.as_deref(), &qualified, &op, hint.as_deref());
                    let before = quote! {
                        let this = ::mlua_ir::__private::this::<Self>(&__lua, __args.pop_front(), #qualified)?;
                    };
                    let body = quote! {
                        #read
                        let __weak = __lua.weak();
                        ::core::mem::drop(__lua);
                        let __ret = ::mlua_ir::__private::call_async(#info, async move { this.#ident(#(#args),*).await }).await?;
                        let __lua = __weak.upgrade();
                        ::mlua_ir::__private::many(::mlua_ir::IntoReturn::into_return(__ret, &__lua, #op)?, &__lua)
                    };
                    let made = function::async_fn(Some(&before), &body);
                    // Made by the host into the methods' `__index` table, which mlua fills with the other methods.
                    index_install.push(quote! {
                        __index.raw_set(#name, ::mlua_ir::__private::async_function(lua, #info, #made)?)?;
                    });
                    quote! {}
                } else {
                    let info = function::call_info(module.as_deref(), &qualified, &op, hint.as_deref());
                    if !mutable {
                        // A function in the `__index` table that finds its own `self`: what mlua does round it is then the
                        // same code for every type.
                        let (takes, read, args) = function::method_args_as(&sig, &quote!(#op), &|_, name| quote!(#name), &quote!(__lua));
                        index_install.push(quote! {
                            ::mlua_ir::__private::put(lua, &__index, #name, |__lua, #takes| {
                                #read
                                let __this = ::mlua_ir::__private::this::<Self>(__lua, __this, #qualified)?;
                                let __guard = ::mlua_ir::__private::enter(#info);
                                ::mlua_ir::IntoReturn::into_return(__this.#ident(#(#args),*), __lua, #op)
                            })?;
                        });
                        continue;
                    }
                    let (takes, read, args) = function::sync_args(&sig, &op, &quote!(__lua));
                    // A function pointer, so that what mlua does round it is compiled once for a type and a number of arguments.
                    quote! {
                        let __call: fn(&::mlua_ir::__private::mlua::Lua, &mut Self, _) -> ::mlua_ir::__private::mlua::Result<_> = |__lua, this, #takes| {
                            #read
                            let __guard = ::mlua_ir::__private::enter(#info);
                            ::mlua_ir::IntoReturn::into_return(this.#ident(#(#args),*), __lua, #op)
                        };
                        methods.add_method_mut(#name, __call);
                    }
                });
            }
            Receiver::None => {
                let op = format!("{base}.{name}");
                statics_ir.push(function::told(&name, &doc_lines(&f.attrs), &sig));
                let info = function::call_info(module.as_deref(), &qualified, &op, hint.as_deref());
                let value = function::lua_function(&quote!(<#self_ty>::#ident), &info, &sig, &op);
                statics_install.push(quote! { table.raw_set(#name, #value)?; });
            }
        }
    }

    // The methods, in an `__index` table that mlua fills with those that take `&mut self` when it makes the metatable. The
    // async ones are made by the host (`Host::async_function`), not by mlua's `add_async_method`.
    let index = if index_install.is_empty() {
        quote!()
    } else {
        quote! {
            fields.add_meta_field_with("__index", |lua: &::mlua_ir::__private::mlua::Lua| {
                let __index = lua.create_table()?;
                #(#index_install)*
                ::mlua_ir::__private::mlua::Result::Ok(__index)
            });
        }
    };

    Ok(quote! {
        #block

        impl ::mlua_ir::ObjectDef for #self_ty {
            fn describe(
                reg: &mut ::mlua_ir::Registry,
            ) -> (::std::vec::Vec<::mlua_ir::ir::Field>, ::std::vec::Vec<::mlua_ir::ir::Function>, ::std::vec::Vec<::mlua_ir::ir::Function>) {
                #[allow(unused_mut)]
                let (mut __methods, mut __statics) = (::mlua_ir::__private::told(reg, &[#(#methods_ir),*]), ::mlua_ir::__private::told(reg, &[#(#statics_ir),*]));
                #(__methods.extend(#shared_methods_ir);)*
                #(__statics.extend(#shared_statics_ir);)*
                (::std::vec![#(#fields_ir),*], __methods, __statics)
            }

            fn statics(
                lua: &::mlua_ir::__private::mlua::Lua,
            ) -> ::mlua_ir::__private::mlua::Result<::mlua_ir::__private::mlua::Table> {
                let table = lua.create_table()?;
                #(#statics_install)*
                table.set_readonly(true);
                Ok(table)
            }
        }

        impl ::mlua_ir::__private::mlua::UserData for #self_ty {
            fn add_fields<F: ::mlua_ir::__private::mlua::UserDataFields<Self>>(fields: &mut F) {
                fields.add_meta_field("__type", #type_name);
                #index
                #(#to_string_install)*
                #(#fields_install)*
            }

            fn add_methods<M: ::mlua_ir::__private::mlua::UserDataMethods<Self>>(methods: &mut M) {
                let _ = &methods;
                #(#methods_install)*
            }
        }
    })
}

/// `#[shared(("name", "doc", some::function, ["argument"]), ...)]` on a function whose last argument is a pointer to the
/// function it calls: one method, or static, for each row, all of them running this one.
fn shared(
    attr: &syn::Attribute,
    signature: &syn::Signature,
    self_ty: &Type,
    module: Option<&str>,
    short: &str,
    base: &str,
) -> syn::Result<(TokenStream, TokenStream)> {
    let method = signature.receiver().is_some();
    let rows = attr.parse_args_with(syn::punctuated::Punctuated::<syn::ExprTuple, syn::Token![,]>::parse_terminated)?;
    let (_, mut sig) = function::read(signature)?;
    let Some(pointer) = sig.params.pop() else {
        return Err(syn::Error::new_spanned(signature, "the last argument is the function to call"));
    };
    let (ident, ty, count) = (&signature.ident, &pointer.ty, rows.len());
    let mut made = Vec::new();
    for row in &rows {
        let mut parts = row.elems.iter();
        let (Some(syn::Expr::Lit(name)), Some(doc), Some(f), Some(args)) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
            return Err(syn::Error::new_spanned(row, "expected `(name, doc, function, [arguments])`"));
        };
        let syn::Lit::Str(name) = &name.lit else { return Err(syn::Error::new_spanned(name, "a name is text")) };
        let name = name.value();
        let op = if method { format!("{base}:{name}") } else { format!("{base}.{name}") };
        let info = function::call_info(module, &format!("{short}.{name}"), &op, None);
        made.push(quote!(::mlua_ir::__private::Row { name: #name, doc: #doc, args: &#args, call: *#info, f: #f }));
    }
    let table = quote!(static __ROWS: [::mlua_ir::__private::Row<#ty>; #count] = [#(#made),*];);
    let one = function::told("", &[], &sig);
    let (op, names, lua) = (quote!(__row.call.op), |i: usize, _: &str| quote!(__row.args[#i]), quote!(__lua));
    let (takes, read, args) = if method { function::method_args_as(&sig, &op, &names, &lua) } else { function::sync_args_as(&sig, &op, &names, &lua) };
    let (this, call) = if method {
        (quote!(let __this = ::mlua_ir::__private::this::<Self>(__lua, __this, __row.call.name)?;), quote!(__this.#ident))
    } else {
        (quote!(), quote!(<#self_ty>::#ident))
    };
    let table_of = if method { quote!(&__index) } else { quote!(&table) };
    let install = quote! { {
        #table
        ::mlua_ir::__private::put_rows(lua, #table_of, &__ROWS, |__lua, #takes, __row: &'static ::mlua_ir::__private::Row<#ty>| {
            #read
            #this
            let __guard = ::mlua_ir::__private::enter(&__row.call);
            ::mlua_ir::IntoReturn::into_return(#call(#(#args,)* __row.f), __lua, __row.call.op)
        })?;
    } };
    Ok((quote!({ #table ::mlua_ir::__private::rows(reg, &#one, &__ROWS) }), install))
}
