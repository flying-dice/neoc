@story-041
Feature: Install by name
  As a neocloud user
  I want neocloud install <name> and the same authenticated API to install a neoc package, Luau or native, into an app, or to install a published neocloud app
  So that I can add what I need to a node by name

  Story: [041 Install by name](../requirements/stories/041-install-by-name.md)

  @ac-1
  Scenario: The install operation requires the node's token
    Given url authUrl
    And path 'api', 'installs'
    And request { name: 'pr128-unknown' }
    When method post
    Then status 401
    And match response.error contains 'bearer token'

  @ac-1
  Scenario: An authenticated install reports the name it could not find
    Given url authUrl
    And path 'api', 'installs'
    And header Authorization = 'Bearer ' + authToken
    And request { name: 'pr128-unknown' }
    When method post
    Then status 404
    And match response.error contains 'pr128-unknown'

  @ac-3
  Scenario: An unresolved dependency leaves the existing app serving
    * call read('support/deploy.feature') { url: '#(authUrl)', app: 'pr128-existing', headers: { Authorization: '#("Bearer " + authToken)' } }
    Given url authUrl
    And path 'apps', 'pr128-existing', ''
    When method get
    Then status 200
    And match response == 'ok'
    Given url authUrl
    And path 'api', 'installs'
    And header Authorization = 'Bearer ' + authToken
    And request { name: 'pr128-missing-dependency', app: 'pr128-existing' }
    When method post
    Then status 404
    And match response.error contains 'pr128-missing-dependency'
    Given url authUrl
    And path 'apps', 'pr128-existing', ''
    When method get
    Then status 200
    And match response == 'ok'
