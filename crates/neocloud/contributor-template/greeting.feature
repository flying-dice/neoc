@story-044 @ac-2
Feature: Use my new platform module in an app
  Story: [044 Contribute a built-in module](../../neoc/requirements/stories/044-contribute-a-built-in-module.md)

  Scenario: A handler can use the module only after the operator grants it
    * def app = 'builtin-greeting'
    * text code =
      """
      require("@neocloud/http").on_request(function()
          local ok, result = pcall(require, "@neocloud/greeting")
          if ok then return result.hello() end
          return tostring(result)
      end)
      """
    Given url nodeUrl
    And path 'api', 'apps', app, 'deployments'
    And request { files: { 'main.luau': '#(code)' }, apis: ['neocloud:http','neocloud:greeting'], grant: ['neocloud:http'] }
    When method post
    Then status 201
    Given url nodeUrl
    And path 'apps', app, ''
    And retry until responseStatus == 200
    When method get
    Then match response contains "isn't granted"
    Given url nodeUrl
    And path 'api', 'apps', app, 'grants', 'neocloud:greeting'
    And request {}
    When method post
    Then status 200
    Given url nodeUrl
    And path 'apps', app, ''
    And retry until response == 'hello'
    When method get
    Then status 200
