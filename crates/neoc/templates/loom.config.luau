-- The project's Lute packages: `lute pkg install` puts them in Packages/.
-- neoc-types holds the type definitions of the runtime's APIs at the neoc this project was made with; .luaurc and
-- .vscode/settings.json point into it. When you upgrade neoc, change its rev and those two paths to match.
return {
	package = {
		name = "{{name}}",
		version = "0.1.0",
		dependencies = {
			neoc_types = {
				name = "neoc-types",
				rev = "{{types_rev}}",
				source = "{{repository}}",
				sourceKind = "github",
			},
		},
	},
}
