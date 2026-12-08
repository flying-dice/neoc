Feature: Require {module} in neoc
  As a module developer
  I want to require {module} like any other module once it is installed and granted
  So that a script cannot load native code nobody allowed

  Scenario: An installed and granted module loads through its alias
    Given {module} is installed where its alias leads
    And the script is allowed {module}
    When the script requires {module}
    Then it gets the module

  Scenario: A module that is not granted is refused
    Given {module} is installed where its alias leads
    And the script is not allowed {module}
    When the script requires {module}
    Then neoc refuses with a permission error naming {module}

  Scenario: A module that is not installed is not found
    Given {module} is not where its alias leads
    And the script is allowed {module}
    When the script requires {module}
    Then neoc reports no library of that name where the alias leads

  Scenario: A bare name finds no library, even with LUA_CPATH naming it, and neoc says how to add the alias
    Given {module} is installed where its alias leads
    And the script is allowed {module}
    When the script requires {module} by its bare name, with LUA_CPATH naming its folder
    Then neoc reports the module is not found and says how to require it through an alias

  Scenario: A module in a folder an alias names loads, granted by its name
    Given {module} is installed in a folder an alias names
    And the script is allowed {module}
    When the script requires {module} through the alias
    Then it gets the module

  Scenario: A module reached by a relative path loads as one reached by an alias
    Given {module} is installed in a folder an alias names
    And the script is allowed {module}
    When the script requires {module} by a relative path
    Then it gets the module

  Scenario: A module reached through an alias that is not granted is refused
    Given {module} is installed in a folder an alias names
    And the script is not allowed {module}
    When the script requires {module} through the alias
    Then neoc refuses with a permission error naming {module}

  Scenario: A module the alias does not lead to is not found
    Given {module} is not in the folder an alias names
    And the script is allowed {module}
    When the script requires {module} through the alias
    Then neoc reports no library of that name where the alias leads

  Scenario: A module built for another neoc is refused through an alias
    Given a copy of {module} built for another neoc is in the folder an alias names
    And the script is allowed {module}
    When the script requires {module} through the alias
    Then neoc refuses the library as built for another neoc
