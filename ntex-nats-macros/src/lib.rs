use proc_macro::TokenStream;
use quote::quote;
use syn::{FnArg, ItemFn, LitStr, parse_macro_input};

#[proc_macro_attribute]
pub fn subject(attr: TokenStream, item: TokenStream) -> TokenStream {
    let subject_lit = parse_macro_input!(attr as LitStr);
    let func = parse_macro_input!(item as ItemFn);

    let vis = &func.vis;
    let name = &func.sig.ident;

    let arg_types: Vec<_> = func
        .sig
        .inputs
        .iter()
        .filter_map(|arg| match arg {
            FnArg::Typed(pat_type) => Some(&pat_type.ty),
            FnArg::Receiver(_) => None,
        })
        .collect();

    let expanded = quote! {
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy)]
        #vis struct #name;

        impl #name {
            #func
        }

        impl<St: 'static> ntex_nats::__private::NatsEndpoint<St> for #name
        where
            #(#arg_types: ntex_nats::__private::FromRequest<St> + 'static,)*
        {
            fn into_factories(self) -> Vec<Box<dyn ntex_nats::__private::NatsServiceFactory<St>>> {
                vec![Box::new(ntex_nats::__private::HandlerEntry::new(
                    #subject_lit.to_string(),
                    Self::#name,
                ))]
            }
        }
    };

    TokenStream::from(expanded)
}
