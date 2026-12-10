# Draft plan: ../../../../plans/package-management-and-creation.md
# The command line and the authenticated API give the same result.
# Both kinds are neoc packages.

Feature: Install an app dependency by name
  As an app author
  I want to add a Luau or native neoc package to one app by its name, from the command line or the API
  with explicit control over which modules the app may use
  So that the dependency and its grants are scoped to that app
