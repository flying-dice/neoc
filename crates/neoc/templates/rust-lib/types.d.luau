export type {{module}} = {
    version: string,
    greet: (who: string) -> string,
}

declare require: ((path: "@{{module}}") -> {{module}})
