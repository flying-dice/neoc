Feature: Types for my editor
  As a module developer
  I want declarations for everything {module} exports
  So that luau-lsp checks my calls and completes the API as it really is

  Scenario: Every export is declared, and nothing else is
    Given the declarations in types/{module}.d.luau
    When I list what require("{module}") exports
    Then every export is declared, a function as a function
    And every declaration is exported
