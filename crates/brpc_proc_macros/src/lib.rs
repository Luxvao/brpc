use proc_macro::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::{parse_macro_input, parse_quote, Block, Error, GenericArgument, Index, ItemFn, PathArguments, ReturnType, Type};

fn check_self(item: Type) -> Result<(), TokenStream> {
    match item {
        Type::Array(arr) => check_self(*arr.elem),
        Type::BareFn(barefn) => {
            for arg in barefn.inputs {
                let out = check_self(arg.ty);

                if out.is_err() {
                    return out;
                }
            }

            if let ReturnType::Type(_, ty) = barefn.output {
                let out = check_self(*ty);

                if out.is_err() {
                    return out;
                }
            }

            Ok(())
        },
        Type::Group(gr) => check_self(*gr.elem),
        Type::Path(path) => {
            if let Some(segment) = path.path.segments.last() {
                if let syn::PathArguments::AngleBracketed(args) = &segment.arguments {
                    for arg in args.args.clone() {
                        if let GenericArgument::Type(ty) = arg {
                            let out = check_self(ty);

                            if out.is_err() {
                                return out;
                            }
                        }
                    }
                }
            }
            
            if path.path.is_ident("Self") {
                return Err(Error::new_spanned(path.path.to_token_stream(), "Type `Self` is not allowed").into_compile_error().into())
            }

            Ok(())
        }
        Type::Tuple(tup) => {
            for typ in tup.elems {
                let out = check_self(typ.clone());

                if out.is_err() {
                    return out;
                }
            }

            Ok(())
        },
        Type::Paren(paren) => check_self(*paren.elem),
        Type::Ptr(ptr) => check_self(*ptr.elem),
        Type::Slice(slice) => check_self(*slice.elem),
        Type::Reference(reference) => check_self(*reference.elem),
        _ => Ok(()),
    }
}

#[proc_macro_attribute]
pub fn procedure(_: TokenStream, item: TokenStream) -> TokenStream {
    let proc_function = parse_macro_input!(item as ItemFn);

    // Now we extract the arguments
    let args = proc_function.sig.inputs.clone();

    // Let's collect it into a Vec<Type>
    let mut arg_types: Vec<Type> = Vec::new();

    for arg in args {
        match arg {
            syn::FnArg::Receiver(rec) => {
                return Error::new_spanned(
                    rec.into_token_stream(),
                    "Type `Self` is not allowed",
                )
                .into_compile_error()
                .into();
            }
            syn::FnArg::Typed(ptype) => {
                let out = check_self(*ptype.ty.clone());

                if out.is_err() {
                    return out.err().unwrap();
                }
                
                arg_types.push(*ptype.ty)
            }
        }
    }

    // Construct "params.0, params.1, ..., params.n"
    let procedure_params_index: Vec<Index> = (0..arg_types.len()).map(|i| Index::from(i)).collect();

    // Extract the return type
    let return_type = match proc_function.sig.output.clone() {
        syn::ReturnType::Default => parse_quote!(()),
        syn::ReturnType::Type(_, ty) => {
            let out = check_self(*ty.clone());

            if out.is_err() {
                return out.err().unwrap();
            }

            *ty
        },
    };

    // Now the function identifier
    let proc_function_ident = proc_function.sig.ident.clone();
    let proc_function_name = proc_function_ident.to_string();

    // Let's construct the identifiers for the register function and the handler
    let reg_function = format_ident!("__reg_{}", proc_function_ident);
    let handler_function = format_ident!("__handler_{}", proc_function_ident);

    quote! {
        #proc_function

        #[::ctor::ctor]
        fn #reg_function() {
            let mut dispatcher_locked = ::brpc::dispatcher::DISPATCHER
                .lock()
                .expect("Dispatcher lock poisoned!");

            dispatcher_locked.register(String::from(#proc_function_name), #handler_function);
        }

        fn #handler_function(dispatcher: &::brpc::dispatcher::Dispatcher, message_encoded: Vec<u8>) -> Result<Vec<u8>, ::brpc::error::RpcError> {
            use ::brpc::messages::Message;
            use ::brpc::error::RpcError;
            use ::brpc::bincode;
            
            let message_decoded: Message<(#(#arg_types,)*), #return_type> = bincode::decode_from_slice(&message_encoded, dispatcher.config).map_err(|_| RpcError::MismatchedParams)?.0;

            if let Message::ProcedureCall { id, params } = message_decoded {
                Ok(bincode::encode_to_vec(#proc_function_ident(#(params.#procedure_params_index),*), dispatcher.config).map_err(|_| RpcError::EncodeError)?)
            } else {
                Err(RpcError::InvalidMessage)
            }
        }
    }
    .into()
}

#[proc_macro_attribute]
pub fn stub(_: TokenStream, item: TokenStream) -> TokenStream {
    let mut stub_function = parse_macro_input!(item as ItemFn);

    // Let's throw an error if the body is not empty
    if !stub_function.block.stmts.is_empty() {
        return Error::new_spanned(stub_function.block.to_token_stream(), "The body of the stub must be empty").into_compile_error().into();
    }

    let mut args_parsed = Vec::new();
    
    let args = stub_function.sig.inputs.clone();
    for arg in args.clone() {
        match arg {
            syn::FnArg::Receiver(rec) => {
                return Error::new_spanned(rec.into_token_stream(), "Type `Self` is not allowed")
                    .into_compile_error()
                    .into();
            }
            syn::FnArg::Typed(ptype) => {
                let out = check_self(*ptype.ty.clone());

                if out.is_err() {
                    return out.err().unwrap();
                }

                args_parsed.push((*ptype.pat, *ptype.ty));
            }
        }
    }

    // Sanitise the return type to make sure it's compatible with brpc
    let ret = match stub_function.sig.output.clone() {
        ReturnType::Default => {
           todo!() 
        }
        ReturnType::Type(_, ty) => {
            if let Type::Path(path_type) = *ty {
                if let Some(last_seg) = path_type.path.segments.last() {
                    if last_seg.ident != format_ident!("Result") {
                        return Error::new_spanned(last_seg.into_token_stream(), "The return type must be a Result<T, brpc::error::RpcError>")
                            .to_compile_error()
                            .into();
                    }
                
                    if let PathArguments::AngleBracketed(angle_brackets) = last_seg.arguments.clone() {
                        let generic_args = angle_brackets.args;

                        if generic_args.len() != 2 {
                            return Error::new_spanned(generic_args.to_token_stream(), "You must pass exactly 2 generic arguments to Result")
                                .into_compile_error()
                                .into();
                        }

                        if let GenericArgument::Type(ref ty) = generic_args[1] {
                            if let Type::Path(path_type_e) = ty {
                                if path_type_e.path.segments
                                    .iter()
                                    .map(|seg| seg.ident.to_string())
                                    .collect::<Vec<_>>() !=
                                ["brpc", "error", "RpcError"] {
                                    return Error::new_spanned(path_type_e.to_token_stream(), "E should be of type RpcError")
                                        .into_compile_error()
                                        .into();
                                }
                            }
                            
                        } else {
                            return Error::new_spanned(generic_args[1].to_token_stream(), "E must be of type RpcError")
                                .into_compile_error()
                                .into();
                        }
                    } else {
                        return quote! {
                            compile_error!("The return type must be a Result<T, brpc::error::RpcError>");
                        }
                        .into();
                    }
                }
            } else {
                return Error::new_spanned(ty.to_token_stream(), "The return type must be a Result<T, brpc::error::RpcError>")
                    .to_compile_error()
                    .into();
            }
        },
    };

    let new_body: Block = parse_quote!{{
    }};

    stub_function.block = Box::new(new_body);

    stub_function.into_token_stream().into()    
}
