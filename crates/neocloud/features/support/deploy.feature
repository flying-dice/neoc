@ignore
Feature: Deploy an app to a node (called by the other features, never run on its own)

  Scenario: Deploy
    * def code = karate.get('code', 'require("neocloud:http").on_request(function() return "ok" end)\n')
    * def apis = karate.get('apis', ['neocloud:http'])
    * def extra = karate.get('extra', {})
    * def body = karate.merge({ files: { 'main.luau': code }, apis: apis, grant_declared: true }, extra)
    * def headers = karate.get('headers', {})
    Given url url
    And headers headers
    And path 'api', 'apps', app, 'deployments'
    And request body
    When method post
    Then status 201
