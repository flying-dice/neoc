@story-038
Feature: Delete an app
  As an operator, I want to delete an app and everything it owns, so that a probe, a mistake or a retired app leaves
  nothing behind and its name can be used again.

  Story: [038-delete-an-app](../requirements/stories/038-delete-an-app.md)

  # Criterion 2 (what the app owned is gone: queues, Postgres roles, sources), 4 (a second node) and 5 (the command
  # line) stay in spec/neocloud/test_038_delete_app.py.

  # Budgets (ms) are ceil(5 x the accepted median of the workload), at least 100: the removed pytest tests' medians in
  # benchmarks/features/references/neocloud-api.json. See README.md, "Timing".

  Background:
    * url nodeUrl
    * configure retry = { count: 40, interval: 250 }
    * def notebook = read('apps/notebook.luau')
    * def notebookApis = ['neocloud:http', 'neocloud:kv', 'neocloud:sql']

  @ac-1
  Scenario: I delete an app, and it is no longer listed, answered or reachable
    * def started = now()
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'gone', code: '#(notebook)', apis: '#(notebookApis)' }
    Given path 'apps', 'gone', 'seed'
    When method get
    Then status 200
    And match response == 'seeded'
    Given path 'api', 'apps', 'gone', 'secrets', 'S'
    And request { value: 'shh' }
    When method put
    Then match [200, 204] contains responseStatus
    Given path 'api', 'apps', 'gone'
    When method delete
    Then status 200
    And match response.deleted == true
    Given path 'api', 'apps'
    When method get
    Then status 200
    And match karate.keysOf(response.apps) !contains 'gone'
    Given path 'api', 'projects'
    When method get
    Then status 200
    And match response.projects[*].name !contains 'gone'
    Given path 'apps', 'gone', 'seed'
    And retry until responseStatus == 404
    When method get
    Then status 404
    Given path 'api', 'apps', 'gone'
    When method delete
    Then status 404
    Given path 'api', 'apps', 'gone', 'grants'
    When method get
    Then status 404
    # As an operator I expect deploying, deleting and seeing the app gone to take within 4,242 ms: ceil(5 x 848.2 ms), test_deleting_an_app_removes_it_and_frees_its_name
    And eval within(started, 4242)

  @ac-1
  Scenario: I deploy under the name of a deleted app and it starts from nothing
    * def started = now()
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'reborn', code: '#(notebook)', apis: '#(notebookApis)' }
    Given path 'apps', 'reborn', 'seed'
    When method get
    Then status 200
    Given path 'api', 'apps', 'reborn', 'secrets', 'S'
    And request { value: 'shh' }
    When method put
    Then match [200, 204] contains responseStatus
    Given path 'apps', 'reborn', 'read'
    When method get
    Then status 200
    And match response == [{ n: 1 }]
    Given path 'api', 'apps', 'reborn'
    When method delete
    Then status 200
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'reborn', code: '#(notebook)', apis: '#(notebookApis)' }
    Given path 'apps', 'reborn', 'read'
    And retry until response == 'no table'
    When method get
    Then status 200
    Given path 'api', 'apps', 'reborn', 'secrets'
    When method get
    Then status 200
    And match response == { secrets: [] }
    # As an operator I expect to get the name back and start from nothing within 4,242 ms: the same budget, ceil(5 x 848.2 ms)
    And eval within(started, 4242)

  @ac-3
  Scenario: I cannot delete an app another app is allowed to use by exact address, unless I force it
    * def started = now()
    * def address = 'kv://owner/shared'
    * def consumer = read('apps/consumer.luau').replace('OWNER', 'owner')
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'owner', extra: { resources: { kv: { shared: { share: '*' } } } } }
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'user', code: '#(consumer)', extra: { resource_allowlist: ['#(address)'] } }
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'glob-user', code: '#(consumer)', extra: { resource_allowlist: ['kv://*/shared'] } }
    Given path 'apps', 'user'
    When method get
    Then status 200
    And match response == 'available'
    Given path 'apps', 'glob-user'
    When method get
    Then status 200
    And match response == 'available'
    # refused, naming the app and the resource but not the app that only holds a glob
    Given path 'api', 'apps', 'owner'
    When method delete
    Then status 409
    And match response.error contains 'user'
    And match response.error contains address
    And match response.error !contains 'glob-user'
    # an agent is refused the same way
    Given path 'mcp'
    And request { jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'delete_app', arguments: { app: 'owner' } } }
    When method post
    Then status 200
    And match response.result.isError == true
    # As an operator I expect the refusal within 1,082 ms of deploying: ceil(5 x 216.3 ms), test_delete_protects_exact_shared_references_and_force_revokes_access
    And eval within(started, 1082)

  @ac-3
  Scenario: I force the deletion, and the apps that used it lose access
    * def started = now()
    * def address = 'kv://forced-owner/shared'
    * def consumer = read('apps/consumer.luau').replace('OWNER', 'forced-owner')
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'forced-owner', extra: { resources: { kv: { shared: { share: '*' } } } } }
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'forced-user', code: '#(consumer)', extra: { resource_allowlist: ['#(address)'] } }
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'forced-glob-user', code: '#(consumer)', extra: { resource_allowlist: ['kv://*/shared'] } }
    Given path 'api', 'apps', 'forced-owner'
    And param force = 'true'
    When method delete
    Then status 200
    And match response.unbound[*] contains '#? _.indexOf("forced-user") >= 0'
    Given path 'apps', 'forced-owner'
    And retry until responseStatus == 404
    When method get
    Then status 404
    Given path 'apps', 'forced-user'
    When method get
    Then status 403
    And match response.error contains "isn't deployed"
    Given path 'apps', 'forced-glob-user'
    When method get
    Then status 403
    And match response.error contains "isn't deployed"
    # As an operator I expect the forced deletion to take effect within 1,082 ms of deploying: the same budget, ceil(5 x 216.3 ms)
    And eval within(started, 1082)
