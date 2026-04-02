use heck::ToUpperCamelCase;
use openapiv3::{
    ArrayType, IntegerFormat, NumberFormat, ReferenceOr, Schema, SchemaKind, StringFormat, Type,
    VariantOrUnknownOrEmpty,
};
use proc_macro2::TokenStream;
use quote::quote;

/// Extract the type name from a `$ref` string and convert to PascalCase.
pub fn ref_to_type_name(reference: &str) -> String {
    reference
        .rsplit('/')
        .next()
        .unwrap_or(reference)
        .to_upper_camel_case()
}

/// Map an OpenAPI schema reference to a Rust type TokenStream.
pub fn map_boxed_schema_to_type(schema_or_ref: &ReferenceOr<Box<Schema>>) -> TokenStream {
    match schema_or_ref {
        ReferenceOr::Reference { reference } => {
            let type_name = ref_to_type_name(reference);
            let ident = quote::format_ident!("{}", type_name);
            quote! { #ident }
        }
        ReferenceOr::Item(schema) => map_schema_kind(&schema.schema_kind),
    }
}

/// Map a SchemaKind to a Rust type TokenStream.
pub fn map_schema_kind(kind: &SchemaKind) -> TokenStream {
    match kind {
        SchemaKind::Type(t) => map_type(t),
        SchemaKind::OneOf { .. } => quote! { serde_json::Value },
        SchemaKind::AnyOf { .. } => quote! { serde_json::Value },
        SchemaKind::AllOf { .. } => quote! { serde_json::Value },
        _ => quote! { serde_json::Value },
    }
}

/// Map an OpenAPI Type to a Rust type TokenStream.
fn map_type(t: &Type) -> TokenStream {
    match t {
        Type::String(s) => map_string_type(s),
        Type::Integer(i) => map_integer_type(i),
        Type::Number(n) => map_number_type(n),
        Type::Boolean(_) => quote! { bool },
        Type::Array(a) => map_array_type(a),
        Type::Object(_) => quote! { std::collections::HashMap<String, serde_json::Value> },
    }
}

fn map_string_type(s: &openapiv3::StringType) -> TokenStream {
    match &s.format {
        VariantOrUnknownOrEmpty::Item(StringFormat::DateTime) => quote! { String },
        VariantOrUnknownOrEmpty::Item(StringFormat::Date) => quote! { String },
        VariantOrUnknownOrEmpty::Item(StringFormat::Password) => quote! { String },
        VariantOrUnknownOrEmpty::Item(StringFormat::Byte) => quote! { Vec<u8> },
        VariantOrUnknownOrEmpty::Item(StringFormat::Binary) => quote! { Vec<u8> },
        _ => quote! { String },
    }
}

fn map_integer_type(i: &openapiv3::IntegerType) -> TokenStream {
    match &i.format {
        VariantOrUnknownOrEmpty::Item(IntegerFormat::Int32) => quote! { i32 },
        VariantOrUnknownOrEmpty::Item(IntegerFormat::Int64) => quote! { i64 },
        _ => quote! { i32 }, // Kiota convention: no format → i32
    }
}

fn map_number_type(n: &openapiv3::NumberType) -> TokenStream {
    match &n.format {
        VariantOrUnknownOrEmpty::Item(NumberFormat::Float) => quote! { f32 },
        VariantOrUnknownOrEmpty::Item(NumberFormat::Double) => quote! { f64 },
        _ => quote! { f32 }, // Kiota convention: no format → f32
    }
}

fn map_array_type(a: &ArrayType) -> TokenStream {
    match &a.items {
        Some(items) => {
            let inner = map_boxed_schema_to_type(items);
            quote! { Vec<#inner> }
        }
        None => quote! { Vec<serde_json::Value> },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ref_to_type_name() {
        assert_eq!(
            ref_to_type_name("#/components/schemas/MyType"),
            "MyType"
        );
        assert_eq!(ref_to_type_name("Inline"), "Inline");
        assert_eq!(
            ref_to_type_name("#/components/schemas/incoming-payment"),
            "IncomingPayment"
        );
    }
}
