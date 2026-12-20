@story-046
Feature: Delete a key from an app's key-value store
  As an operator of a NeoCloud node, I want to delete a key from an app's key-value store as well as read it, so that I
  can remove stale data without deploying code just to do it.

  Story: [046-delete-a-key-from-an-app-s-key-value-store](../requirements/stories/046-delete-a-key-from-an-app-s-key-value-store.md)

  Background:
    * url nodeUrl
    * def kvApis = ['neocloud:http', 'neocloud:kv', '@neoc/json']

  @ac-1
  Scenario: I delete a key, and it is gone from the app and from the listing
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'kv-del', code: '#(read("apps/kv.luau"))', apis: '#(kvApis)' }
    Given path 'apps', 'kv-del', 'put', 'stale'
    And request { a: 1 }
    When method post
    Then status 200
    Given path 'apps', 'kv-del', 'put', 'kept'
    And request { b: 2 }
    When method post
    Then status 200
    Given path 'api', 'apps', 'kv-del', 'kv', 'stale'
    When method delete
    Then status 204
    Given path 'apps', 'kv-del', 'get', 'stale'
    When method get
    Then status 404
    Given path 'api', 'apps', 'kv-del', 'kv'
    When method get
    Then status 200
    And match response.entries[*].key == ['kept']

  @ac-1
  Scenario: I delete a key whose name holds a slash
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'kv-del-slash', code: '#(read("apps/kv.luau"))', apis: '#(kvApis)' }
    Given path 'apps', 'kv-del-slash', 'put', 'a/b'
    And request { a: 1 }
    When method post
    Then status 200
    # Karate's path keeps a slash inside a segment as a separator, so the key is sent encoded by hand
    Given url nodeUrl + '/api/apps/kv-del-slash/kv/a%2Fb'
    When method delete
    Then status 204
    Given url nodeUrl
    And path 'api', 'apps', 'kv-del-slash', 'kv'
    When method get
    Then status 200
    And match response.entries == []

  @ac-2
  Scenario: I delete a key that does not exist, and I am told so and nothing else changes
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'kv-del-missing', code: '#(read("apps/kv.luau"))', apis: '#(kvApis)' }
    Given path 'apps', 'kv-del-missing', 'put', 'kept'
    And request { b: 2 }
    When method post
    Then status 200
    Given path 'api', 'apps', 'kv-del-missing', 'kv', 'never-there'
    When method delete
    Then status 404
    And match response.error == 'no such key'
    Given path 'api', 'apps', 'kv-del-missing', 'kv'
    When method get
    Then status 200
    And match response.entries[*].key == ['kept']

  @ac-3
  Scenario: A caller without a valid token is refused, and the key remains
    * def auth = { Authorization: '#("Bearer " + authToken)' }
    * call read('support/deploy.feature') { url: '#(authUrl)', app: 'kv-del-auth', code: '#(read("apps/kv.luau"))', apis: '#(kvApis)', headers: '#(auth)' }
    Given url authUrl
    And path 'apps', 'kv-del-auth', 'put', 'guarded'
    And request { a: 1 }
    When method post
    Then status 200
    Given url authUrl
    And path 'api', 'apps', 'kv-del-auth', 'kv', 'guarded'
    When method delete
    Then status 401
    Given url authUrl
    And path 'api', 'apps', 'kv-del-auth', 'kv', 'guarded'
    And header Authorization = 'Bearer wrong-token'
    When method delete
    Then status 401
    Given url authUrl
    And path 'apps', 'kv-del-auth', 'get', 'guarded'
    When method get
    Then status 200
    And match response == { a: 1 }

  @ac-4
  Scenario: I delete a key from a namespace another app shares, the same as from the app's own
    * def writer = read('apps/shared-writer.luau').replace('OWNER', 'kv-del-owner')
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'kv-del-owner', extra: { resources: { kv: { shared: { share: '*' } } } } }
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'kv-del-writer', code: '#(writer)', extra: { resource_allowlist: ['kv://kv-del-owner/shared'] } }
    Given path 'apps', 'kv-del-writer', 'put', 'orphan'
    When method get
    Then status 200
    Given path 'apps', 'kv-del-writer', 'put', 'kept'
    When method get
    Then status 200
    Given path 'api', 'apps', 'kv-del-owner', 'kv', 'orphan'
    And param namespace = 'shared'
    When method delete
    Then status 204
    Given path 'apps', 'kv-del-writer', 'get', 'orphan'
    When method get
    Then status 404
    Given path 'api', 'apps', 'kv-del-owner', 'kv'
    And param namespace = 'shared'
    When method get
    Then status 200
    And match response.entries[*].key == ['kept']

  @ac-5
  Scenario: An agent deletes a key with the operator MCP, beside the read
    * def writer = read('apps/shared-writer.luau').replace('OWNER', 'kv-mcp-owner')
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'kv-mcp-owner', extra: { resources: { kv: { shared: { share: '*' } } } } }
    * call read('support/deploy.feature') { url: '#(nodeUrl)', app: 'kv-mcp-writer', code: '#(writer)', extra: { resource_allowlist: ['kv://kv-mcp-owner/shared'] } }
    Given path 'apps', 'kv-mcp-writer', 'put', 'orphan'
    When method get
    Then status 200
    Given path 'mcp'
    And request { jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'kv_list', arguments: { app: 'kv-mcp-owner', namespace: 'shared' } } }
    When method post
    Then status 200
    * json listed = response.result.content[0].text
    And match listed[*].key == ['orphan']
    Given path 'mcp'
    And request { jsonrpc: '2.0', id: 2, method: 'tools/call', params: { name: 'kv_delete', arguments: { app: 'kv-mcp-owner', namespace: 'shared', key: 'orphan' } } }
    When method post
    Then status 200
    * json deleted = response.result.content[0].text
    And match deleted == { app: 'kv-mcp-owner', key: 'orphan', deleted: true }
    Given path 'mcp'
    And request { jsonrpc: '2.0', id: 3, method: 'tools/call', params: { name: 'kv_delete', arguments: { app: 'kv-mcp-owner', namespace: 'shared', key: 'orphan' } } }
    When method post
    Then status 200
    * json again = response.result.content[0].text
    And match again.deleted == false
    Given path 'apps', 'kv-mcp-writer', 'get', 'orphan'
    When method get
    Then status 404
