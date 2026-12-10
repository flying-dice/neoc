@story-044
Feature: Contribute a built-in module
  As a contributor to neoc or neocloud
  I want a documented, templated path to add a built-in module to the runtime I am extending
  So that it ships with that runtime under its normal permission policy

  Story: [044 Contribute a built-in module](../requirements/stories/044-contribute-a-built-in-module.md)

  # Criterion 2 runs against each rebuilt runtime with its contributor-template/greeting.feature.

  @ac-1
  Scenario Outline: Find the module contribution template for my runtime
    Then the `<runtime>` requirements index links to a built-in module contribution template

    Examples:
      | runtime  |
      | neoc     |
      | neocloud |
