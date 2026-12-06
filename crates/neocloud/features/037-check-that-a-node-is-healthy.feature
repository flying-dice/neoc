@story-037
Feature: Check that a node is healthy
  As a platform engineer, I want a health address and a description of how a node is set up, so that a load balancer
  can use it and I can see what the node is running with.

  Story: [037-check-that-a-node-is-healthy](../requirements/stories/037-check-that-a-node-is-healthy.md)

  # Criterion 1's 503 when Postgres stops and criterion 3's start-up warnings need to kill a database and read a node's
  # log, so they stay in spec/neocloud/test_037_health_and_auth.py.

  # Every request answers within 100 ms, the floor of the budget rule (ceil(5 x the accepted median of the workload), at
  # least 100 ms; README.md, "Timing"): the removed pytest tests' medians in benchmarks/features/references/neocloud-api.json
  # are 1.1 to 10 ms for healthz, the console, each refusal and the token round trip. test_platform_reports_adapters_modules_limits_and_security
  # measured 3,888 ms because it also started a node (a feature's nodes are started by run.sh), so its GETs take the floor too.

  @ac-1
  Scenario: A load balancer checks a node that needs a token, without one
    Given url authUrl
    And path 'api', 'healthz'
    When method get
    Then status 200
    And match response == { ok: true, node: 'feature-auth' }
    # As a load balancer I expect the health check to answer within 100 ms (test_healthz_answers_200_with_the_node_name_and_needs_no_token: 1.3 ms)
    And assert responseTime < 100

  @ac-2
  Scenario: A platform engineer sees how a single node is set up
    Given url nodeUrl
    And path 'api', 'platform'
    When method get
    Then status 200
    And assert responseTime < 100
    And match response.node == 'feature-open'
    And match response.adapters contains { store: '#notnull', kv: '#notnull', sql: '#notnull', cache: '#notnull', queue: '#notnull', secrets: '#notnull', bundles: '#notnull', source: '#notnull', telemetry: '#notnull' }
    And match response.modules == { platform: '#[]', library: '#[]', native: '#[]' }
    And match response.modules.platform contains 'neocloud:http'
    And match response.limits == { call_budget_ms: '#number', vm_memory_mb: '#number', pool_size: '#number', idle_evict_secs: '#number', bundle_bytes: '#number' }
    # a single node makes its own key, so its secrets are encrypted: the debug binary's and the candidate image's embedded node alike
    And match response.security == { api_token: false, secrets_encrypted: true }

  @ac-2
  Scenario: A platform engineer sees that a node needs a token and has a cluster key
    Given url authUrl
    And path 'api', 'platform'
    And header Authorization = 'Bearer ' + authToken
    When method get
    Then status 200
    And assert responseTime < 100
    And match response.security == { api_token: true, secrets_encrypted: true }

  @ac-2
  Scenario: An agent reads the same description through MCP
    Given url nodeUrl
    And path 'mcp'
    And request { jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'platform_info', arguments: {} } }
    When method post
    Then status 200
    And assert responseTime < 100
    And def info = karate.fromString(response.result.content[0].text)
    And match info.adapters.cache == 'postgres'

  @ac-4
  Scenario: Anyone opens the console without a token
    Given url authUrl
    And path 'console/'
    When method get
    Then status 200
    And assert responseTime < 100
    And match response contains '<title>NeoCloud</title>'

  @ac-4
  Scenario: The console address without a slash redirects, still without a token
    Given url authUrl
    And path 'console'
    And configure followRedirects = false
    When method get
    Then match [301, 308] contains responseStatus
    And assert responseTime < 100

  @ac-4
  Scenario: Apps are outside the token's guard
    Given url authUrl
    And path 'apps', 'nothing', ''
    When method get
    Then status 404
    And assert responseTime < 100

  @ac-4
  Scenario Outline: A client without the token is refused on <method> <path>
    Given url authUrl + '<path>'
    When method <method>
    Then status 401
    # As a client without the token I expect to be refused within 100 ms (test_every_control_route_and_mcp_require_the_token_when_one_is_set: 1.1 to 1.6 ms)
    And assert responseTime < 100
    Given url authUrl + '<path>'
    And header Authorization = 'Bearer wrong-token'
    When method <method>
    Then status 401
    # As a client without the token I expect to be refused within 100 ms (test_every_control_route_and_mcp_require_the_token_when_one_is_set: 1.1 to 1.6 ms)
    And assert responseTime < 100

    Examples:
      | method | path |
      | GET    | /api/platform |
      | GET    | /api/cluster |
      | GET    | /api/apps |
      | GET    | /api/projects |
      | GET    | /api/templates |
      | GET    | /api/apps/x/deployments |
      | GET    | /api/apps/x/deployments/abc |
      | GET    | /api/apps/x/grants |
      | GET    | /api/apps/x/grants-history |
      | DELETE | /api/apps/x/grants/lib:json |
      | GET    | /api/apps/x/secrets |
      | DELETE | /api/apps/x/secrets/S |
      | GET    | /api/apps/x/kv |
      | GET    | /api/apps/x/logs |
      | GET    | /api/apps/x/queues |
      | GET    | /api/sources |
      | GET    | /api/apps/x/source |
      | DELETE | /api/apps/x/source |
      | GET    | /api/adapters |
      | DELETE | /api/adapters/a |

  @ac-4
  Scenario Outline: A client without the token is refused on <method> <path> with a body
    Given url authUrl + '<path>'
    And request {}
    When method <method>
    Then status 401
    # As a client without the token I expect to be refused within 100 ms (test_every_control_route_and_mcp_require_the_token_when_one_is_set: 1.1 to 1.6 ms)
    And assert responseTime < 100
    Given url authUrl + '<path>'
    And header Authorization = 'Bearer wrong-token'
    And request {}
    When method <method>
    Then status 401
    # As a client without the token I expect to be refused within 100 ms (test_every_control_route_and_mcp_require_the_token_when_one_is_set: 1.1 to 1.6 ms)
    And assert responseTime < 100

    Examples:
      | method | path |
      | POST   | /api/apps/x/init |
      | POST   | /api/apps/x/deployments |
      | POST   | /api/apps/x/rollback |
      | POST   | /api/apps/x/invoke |
      | PUT    | /api/apps/x/grants |
      | POST   | /api/apps/x/grants |
      | POST   | /api/apps/x/grants/lib:json |
      | PUT    | /api/apps/x/secrets/S |
      | POST   | /api/apps/x/sql |
      | POST   | /api/apps/x/queues/q/messages |
      | POST   | /api/apps/x/dead-letters/redrive |
      | PUT    | /api/apps/x/source |
      | POST   | /api/apps/x/source/sync |
      | POST   | /api/apps/x/source/releases/v1/deploy |
      | POST   | /api/adapters |
      | POST   | /api/adapters/a/activate |
      | POST   | /mcp |

  @ac-4
  Scenario: An operator with the token is served, and a webhook uses its own secret instead
    Given url authUrl
    And path 'api', 'apps'
    And header Authorization = 'Bearer ' + authToken
    When method get
    Then status 200
    And assert responseTime < 100
    * call read('support/deploy.feature') { url: '#(authUrl)', app: 'auth-app', headers: { Authorization: '#("Bearer " + authToken)' } }
    Given url authUrl
    And path 'apps', 'auth-app', ''
    When method get
    Then status 200
    And assert responseTime < 100
    Given url authUrl
    And path 'api', 'webhooks', 'auth-app', '0000000000000000000000000000000000000000000000000000000000000000'
    And request {}
    When method post
    Then status 404

  @ac-4
  Scenario: A node with no token leaves its control API open
    Given url nodeUrl
    And path 'api', 'apps'
    When method get
    Then status 200
    And assert responseTime < 100
    Given url nodeUrl
    And path 'mcp'
    And request { jsonrpc: '2.0', id: 1, method: 'tools/list' }
    When method post
    Then status 200
    And assert responseTime < 100
