@story-045
Feature: Run the same apps in separate namespaces
  As an operator, I want to deploy an app into a namespace, so that one node can run a production and a development copy
  of the same apps side by side, each with its own data, routes, grants and deployments.

  Story: [045-run-the-same-apps-in-separate-namespaces](../requirements/stories/045-run-the-same-apps-in-separate-namespaces.md)

  # Criteria 5 and 6 (a namespace's own listener, its previews and draining, and an app that cannot tell its namespace)
  # need a node started with --namespace-listen and stay in spec/neocloud/test_045_namespaces.luau, which also checks
  # criteria 1-7 in more depth; criterion 8 is ../console/features/045-run-the-same-apps-in-separate-namespaces.feature.

  Background:
    * url nodeUrl
    * configure retry = { count: 40, interval: 250 }
    * def stamp = '' + java.lang.System.nanoTime()
    * def ns = 'dev' + stamp.substring(stamp.length - 9)
    * def tools = 'tools' + stamp
    * def caller = 'caller' + stamp
    * def toolsCode = read('apps/tools.luau')
    * def provider = function(copy) { return toolsCode.split('COPY').join(copy) }
    * def consumer = read('apps/caller.luau').split('PROVIDER').join(tools)
    * def exports = { exports: { hello: { share: ['#(caller)'] } } }
    * def allowlist = { resource_allowlist: ['#("ipc://" + tools + "/hello")'] }

  @ac-1
  Scenario Outline: A namespace is 1-16 lowercase letters and digits, starting with a letter: <namespace> is refused
    Given path 'api', 'apps', '<namespace>~' + tools, 'deployments'
    And request { files: { 'main.luau': 'require("neocloud:http").on_request(function() return "ok" end)' }, apis: ['neocloud:http'] }
    When method post
    Then status 400
    And match response.error contains 'namespace'

    Examples:
      | namespace         |
      | Dev               |
      | 1dev              |
      | abcdefghijklmnopq |
      | de-v              |

  @ac-1
  Scenario: A namespace of 16 characters is accepted, and an app outside one keeps its route
    * def deployedLong = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#("abcdefghijklmnop~" + tools)' }
    * def deployedPlain = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(tools)' }
    Given path 'apps', tools
    When method get
    Then status 200
    And match response == 'ok'

  @ac-2
  Scenario: The control API takes a qualified name and lists every namespace's apps
    * def qualified = ns + '~' + tools
    * def deployed = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(qualified)' }
    Given path 'api', 'apps', qualified, 'grants'
    When method get
    Then status 200
    And match response.granted == ['neocloud:http']
    Given path 'api', 'projects'
    When method get
    Then status 200
    * def listed = karate.filter(response.projects, function(p) { return p.app == qualified })
    And match listed == '#[1]'
    And match listed[0] contains { app: '#(qualified)', namespace: '#(ns)', name: '#(tools)' }

  @ac-3 @ac-4
  Scenario: An app calls the export of the app of that name in its own namespace
    * def deployedProd = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(tools)', code: '#(provider("default"))', extra: '#(exports)' }
    * def deployedDev = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(ns + "~" + tools)', code: '#(provider("dev"))', extra: '#(exports)' }
    * def callerProd = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(caller)', code: '#(consumer)', extra: '#(allowlist)' }
    * def callerDev = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(ns + "~" + caller)', code: '#(consumer)', extra: '#(allowlist)' }
    Given path 'apps', caller
    When method get
    Then status 200
    And match response == 'default says hello to caller'
    Given path 'apps', ns + '~' + caller
    When method get
    Then status 200
    And match response == 'dev says hello to caller'

  @ac-3 @ac-4
  Scenario: A namespace without the provider gets no answer from the default app's
    * def deployedProd = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(tools)', code: '#(provider("default"))', extra: '#(exports)' }
    * def deployedDev = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(ns + "~" + tools)', code: '#(provider("dev"))', extra: '#(exports)' }
    * def callerDev = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(ns + "~" + caller)', code: '#(consumer)', extra: '#(allowlist)' }
    * def other = 'qa' + stamp.substring(stamp.length - 9)
    * def callerQa = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(other + "~" + caller)', code: '#(consumer)', extra: '#(allowlist)' }
    Given path 'apps', other + '~' + caller
    When method get
    Then status 502
    And match response.error contains tools + " isn't deployed"
    And match response.error !contains 'says hello'
    Given path 'apps', ns + '~' + caller
    When method get
    Then status 200
    And match response == 'dev says hello to caller'
    # the dev caller's exact reference holds the dev provider's deletion back, so it is forced
    Given path 'api', 'apps', ns + '~' + tools
    When method delete
    Then status 409
    And match response.error contains ns + '~' + caller
    Given path 'api', 'apps', ns + '~' + tools
    And param force = true
    When method delete
    Then status 200
    Given path 'apps', ns + '~' + caller
    And retry until responseStatus == 502
    When method get
    Then status 502
    And match response.error contains tools + " isn't deployed"
    Given path 'apps', tools
    When method get
    Then status 200
    And match response == 'default'

  @ac-4
  Scenario: A share list names apps of the provider's own namespace
    * def deployedDev = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(ns + "~" + tools)', code: '#(provider("dev"))', extra: '#(exports)' }
    * def strangerDev = call read('support/deploy.feature') { url: '#(nodeUrl)', app: '#(ns + "~stranger" + stamp)', code: '#(consumer)', extra: '#(allowlist)' }
    Given path 'apps', ns + '~stranger' + stamp
    When method get
    Then status 502
    And match response.error contains "doesn't share"

  @ac-7
  Scenario: A deploy whose SQL role Postgres would cut is refused before anything is stored
    * def long = ('long' + stamp + 'xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx').substring(0, 48)
    * def qualified = 'abcdefghijklmnop~' + long
    Given path 'api', 'apps', qualified, 'deployments'
    And request { files: { 'main.luau': 'require("neocloud:http").on_request(function() return "ok" end)' }, apis: ['neocloud:http'] }
    When method post
    Then status 400
    And match response.error contains '63'
    Given path 'api', 'apps', qualified, 'deployments'
    When method get
    Then status 200
    And match response == { revisions: [] }
