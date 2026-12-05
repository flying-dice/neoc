Feature: Require {module} in neoc
  As a module developer
  I want to require {module} like any other module once it is installed and granted
  So that a script cannot load native code nobody allowed

  Scenario: An installed and granted module loads
    Given {module} is installed on LUA_CPATH
    And the script is allowed {module}
    When the script requires {module}
    Then it gets the module

  Scenario: A module that is not granted is refused
    Given {module} is installed on LUA_CPATH
    And the script is not allowed {module}
    When the script requires {module}
    Then neoc refuses with a permission error naming {module}

  Scenario: A module that is not installed is not found
    Given {module} is not on LUA_CPATH
    And the script is allowed {module}
    When the script requires {module}
    Then neoc reports the module is not found and lists the paths it tried
