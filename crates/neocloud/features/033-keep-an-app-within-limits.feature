@story-033
Feature: Keep an app within limits
  As an operator, I want each app to run within time and memory budgets, so that one app cannot take down a node.

  Story: [033-keep-an-app-within-limits](../requirements/stories/033-keep-an-app-within-limits.md)

  # Criteria 1 to 7 are checked by spec/neocloud/test_033_limits.py and the sandbox's tests.

  @ac-8
  Scenario: An app reads its heap's size but cannot run a full collection
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'collect-limits', code: '#(read("apps/collect.luau"))', apis: ['neocloud:http'] }
    Given url nodeUrl
    And path 'apps', 'collect-limits'
    When method get
    Then status 200
    And match response contains 'count: number true'
    And match response contains "collectgarbage(): false collectgarbage must be called with 'count'"
    And match response contains "collectgarbage(\"collect\"): false collectgarbage must be called with 'count'"
