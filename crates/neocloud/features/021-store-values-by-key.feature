@story-021
Feature: Store values by key
  As an app author, I want to store values by key, so that an app keeps what it learns between requests.

  Story: [021-store-values-by-key](../requirements/stories/021-store-values-by-key.md)

  # Criterion 1 reads a value on a second node of a cluster, so it stays in spec/neocloud/test_021_kv.py until the
  # features can start more than one node.

  Background:
    * callonce read('support/deploy.feature') { url: '#(nodeUrl)', app: 'kv-notes', code: '#(read("apps/kv.luau"))', apis: ['neocloud:http', 'neocloud:kv', 'lib:json'] }
    * url nodeUrl

  # Budgets (ms) are ceil(5 x the accepted median of the workload), at least 100: the removed pytest tests' medians in
  # benchmarks/features/references/neocloud-api.json. See README.md, "Timing".

  @ac-2
  Scenario: A value I store with a time to live is gone once it expires
    * def started = now()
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
    # As a user I expect the value to be gone within 7,578 ms of storing it: ceil(5 x 1,515.5 ms), test_a_value_with_a_ttl_is_gone_after_it_expires
    And eval within(started, 7578)

  @ac-3
  Scenario: Listing keys returns a page of them by prefix, in key order, 100 by default
    * def started = now()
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
    # As a user I expect to seed and list a page within 3,673 ms: ceil(5 x 734.5 ms), test_list_returns_keys_by_prefix_with_a_limit
    And eval within(started, 3673)

  @ac-3
  Scenario Outline: Listing keys honours a limit of <limit>, up to 1,000
    * def started = now()
    Given path 'apps', 'kv-notes', 'seed', 'n-'
    When method get
    Then status 200
    Given path 'apps', 'kv-notes', 'list', 'n-', '<limit>'
    When method get
    Then status 200
    And match response == '#[<returned>]'
    # As a user I expect to seed and list within 3,673 ms: the same budget, ceil(5 x 734.5 ms), test_list_returns_keys_by_prefix_with_a_limit
    And eval within(started, 3673)

    Examples:
      | limit | returned |
      | 7     | 7        |
      | 5000  | 1000     |

  @ac-3
  Scenario: Listing keys only returns the prefix I asked for, and the control API lists the same
    * def started = now()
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
    # As a user I expect both listings within 3,673 ms of seeding: the same budget, ceil(5 x 734.5 ms), test_list_returns_keys_by_prefix_with_a_limit
    And eval within(started, 3673)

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
    # As a user I expect the read to answer within 100 ms: the floor, test_values_reach_the_script_as_handles_not_tables took 3.3 ms
    And assert responseTime < 100
