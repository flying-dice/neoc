pub(crate) fn crowded_aliases(kib: usize) -> String {
    let mut json = String::from(r#"{"aliases":{"mine":"./existing-code""#);
    for n in 0.. {
        let field = format!(r#","local-{n}":"./src/local-{n}""#);
        if json.len() + field.len() + 2 > kib * 1024 {
            break;
        }
        json.push_str(&field);
    }
    json.push_str("}}");
    json
}

pub(crate) fn long_manifest(kib: usize) -> String {
    let body = "\nreturn {package={name='consumer'}}";
    let prefix = "-- ";
    format!(
        "{prefix}{}{body}",
        "a".repeat(kib * 1024 - prefix.len() - body.len())
    )
}
