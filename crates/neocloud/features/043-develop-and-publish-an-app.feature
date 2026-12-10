@story-043
Feature: Develop and publish an app
  As a neocloud app author
  I want to scaffold an app with neocloud init, run neocloud dev from its directory to start a local neocloud node that redeploys on save, and publish it as an installable release through the existing release flow
  So that I can iterate quickly and share the app

  Story: [043 Develop and publish an app](../requirements/stories/043-develop-and-publish-an-app.md)

  # The CLI development loop and release flow have their own black-box checks linked from the story.
  @ac-1
  Scenario: The starter app is ready to serve
    Given url nodeUrl
    And path 'api', 'apps', 'pr128-hello', 'init'
    And request { template: 'hello' }
    When method post
    Then status 201
    Given url nodeUrl
    And path 'apps', 'pr128-hello', ''
    And retry until responseStatus == 200
    When method get
    Then status 200
    And match response contains { app: 'pr128-hello', version: 'v1' }
