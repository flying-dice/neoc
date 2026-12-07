@story-021
Feature: Store values by key
  As an app author, I want to store values by key, so that an app keeps what it learns between requests.

  Story: [021-store-values-by-key](../requirements/stories/021-store-values-by-key.md)

  # Criterion 1 reads a value on a second node of a cluster, so it stays in spec/neocloud/test_021_kv.py until the
  # features can start more than one node.

  Background:
    * callonce read('support/deploy.feature') { url: '#(nodeUrl)', app: 'kv-notes', code: '#(read("apps/kv.luau"))', apis: ['neocloud:http', 'neocloud:kv', '@neoc/json'] }
    * url nodeUrl

  @ac-2
  Scenario: A value I store with a time to live is gone once it expires
    Given path 'apps', 'kv-notes', 'ttl', 'short-lived'
    When method get
    Then status 200
    Given path 'apps', 'kv-notes', 'get', 'short-lived'
    When method get
    Then status 200
    * configure retry = { count: 40, interval: 250 }
    Given path 'apps', 'kv-notes', 'get', 'short-lived'
    And retry until responseStatus == 404
    When method get
    Then status 404
    Given path 'api', 'apps', 'kv-notes', 'kv'
    And param prefix = 'short-'
    When method get
    Then status 200
    And match response.entries == []

  @ac-3
  Scenario: Listing keys returns a page of them by prefix, in key order, 100 by default
    Given path 'apps', 'kv-notes', 'seed', 'n-'
    When method get
    Then status 200
    Given path 'apps', 'kv-notes', 'list', 'n-'
    When method get
    Then status 200
    And match response == '#[100]'
    And match response[0].key == 'n-0001'
    And match response[99].key == 'n-0100'
    * def keys = $response[*].key
    And match keys == karate.sort(keys, function(k) { return k })

  @ac-3
  Scenario Outline: Listing keys honours a limit of <limit>, up to 1,000
    Given path 'apps', 'kv-notes', 'seed', 'n-'
    When method get
    Then status 200
    Given path 'apps', 'kv-notes', 'list', 'n-', '<limit>'
    When method get
    Then status 200
    And match response == '#[<returned>]'

    Examples:
      | limit | returned |
      | 7     | 7        |
      | 5000  | 1000     |

  @ac-3
  Scenario: Listing keys only returns the prefix I asked for, and the control API lists the same
    Given path 'apps', 'kv-notes', 'seed', 'n-'
    When method get
    Then status 200
    Given path 'apps', 'kv-notes', 'seed', 'other-'
    When method get
    Then status 200
    Given path 'apps', 'kv-notes', 'list', 'other-', '3'
    When method get
    Then status 200
    And match each response == { key: '#regex other-.*', value: '#notnull', expires_in_secs: '#ignore' }
    Given path 'api', 'apps', 'kv-notes', 'kv'
    And param prefix = 'n-'
    When method get
    Then status 200
    And match response.entries == '#[1000]'

  @ac-4
  Scenario: A value reaches my script as a handle on one document, not copied into a table
    Given path 'apps', 'kv-notes', 'put', 'doc'
    And request { a: [1, 2, 3] }
    When method post
    Then status 200
    Given path 'apps', 'kv-notes', 'kind'
    When method get
    Then status 200
    And match response == { is_table: false, kind: '#? _ != "table"' }
    Given path 'apps', 'kv-notes', 'get', 'doc'
    When method get
    Then status 200
    And match response == { a: [1, 2, 3] }
