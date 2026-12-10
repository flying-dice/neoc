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

  @ac-3
  Scenario: Admission rejects a damaged sealed dependency revision and preserves grants
    * call read('support/deploy.feature') { url: '#(authUrl)', app: 'pr128-admission', headers: { Authorization: '#("Bearer " + authToken)' } }
    * url authUrl
    * configure headers = { Authorization: '#("Bearer " + authToken)' }
    Given path 'api', 'apps', 'pr128-admission', 'grants'
    When method get
    Then status 200
    * def before = response
    Given path 'api', 'apps'
    When method get
    Then status 200
    * def active = response.apps['pr128-admission']
    Given path 'api', 'installs'
    And param name = 'owner/sample'
    And param app = 'pr128-admission'
    And header Content-Type = 'application/vnd.neoc.app+ntar'
    And request 'damaged'
    When method post
    Then status 400
    And match response.error contains 'refused'
    Given path 'api', 'apps', 'pr128-admission', 'grants'
    When method get
    Then status 200
    And match response == before
    Given path 'api', 'apps'
    When method get
    Then status 200
    And match response.apps['pr128-admission'] == active

  @ac-4
  Scenario: A revision precondition applies only to sealed dependency installs
    Given url authUrl
    And path 'api', 'installs'
    And header Authorization = 'Bearer ' + authToken
    And param base_revision = 'earlier'
    And request { name: 'pr128-unknown' }
    When method post
    Then status 400
    And match response.error contains 'base_revision'
