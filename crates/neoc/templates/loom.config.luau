-- The project's Lute packages: `lute pkg install` puts them in Packages/.
-- neoc-types holds the type definitions of the runtime's APIs at the neoc this project was made with (a release tags
-- them types-v<version>). .luaurc and .vscode/settings.json point into it: when you upgrade neoc, change rev and those
-- paths to the new version, Packages/neoc-types@types-v<version>/.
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
