@story-032
Feature: Manage one app in the console
  As an app developer
  I want pages for an app's overview, code, deployments, environment, key-value, SQL, queues and logs
  So that I can run it without the command line

  Story: [032 Manage one app in the console](../../requirements/stories/032-manage-one-app-in-the-console.md)
  Criteria not written here yet are still checked by spec/neocloud/ui.

  # Budgets (ms) run from the user's action to the result on screen. Each is ceil(5 x the accepted median of the
  # workload), at least 100 ms, from the removed pytest UI tests in benchmarks/features/references/neocloud-ui.json (a
  # whole journey, page load included, so the budget cannot flake). See ../../features/README.md, "Timing".

  @ac-1
  Scenario: I try my app from its overview
    * def app = 'try' + java.lang.System.nanoTime()
    * call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(app)', code: '#(read("apps/pong.luau"))' }
    Given driver nodeUrl + '/console/#/p/' + app
    And waitFor(t('overview-page'))
    And waitFor(t('overview-live-revision'))
    * def started = now()
    When clear(t('try-it-path'))
    And input(t('try-it-path'), '/')
    And click(t('try-it-send'))
    Then waitForText(t('try-it-status'), '200')
    And match text(t('try-it-status')) == '200'
    And waitForText(t('try-it-response'), 'pong from the app')
    And match text(t('try-it-result')) contains nodeName
    # As a user I expect to see my app's response within 1,473 ms of sending: ceil(5 x 294.6 ms), test_overview_runs_a_request_against_the_app_and_shows_the_response
    And eval within(started, 1473)

  @ac-1
  Scenario: I send a body with a POST from the overview
    * def app = 'post' + java.lang.System.nanoTime()
    * def payload = 'payload-' + java.lang.System.nanoTime()
    * call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(app)', code: '#(read("apps/echo.luau"))' }
    Given driver nodeUrl + '/console/#/p/' + app
    And waitFor(t('overview-page'))
    When select(t('try-it-method'), 'POST')
    And waitFor(t('try-it-body'))
    * def started = now()
    And input(t('try-it-body'), payload)
    And click(t('try-it-send'))
    Then waitForText(t('try-it-status'), '200')
    And waitForText(t('try-it-response'), payload)
    And match text(t('try-it-response')) == 'POST got ' + payload
    # As a user I expect to see the response to my POST within 1,473 ms of typing the body: the overview's budget, ceil(5 x 294.6 ms)
    And eval within(started, 1473)

  # Criterion 4 names SQL among the pages; Environment, Key-value, Queues and Logs are still in spec/neocloud/ui.
  @ac-4 @ac-022-4
  Scenario: I read my app's rows on the SQL page
    * def sql = call read('support/notes-app.feature')
    * driver sql.page
    * waitFor(t('table-notes'))
    * def started = now()
    * call read('support/run-statement.feature') { statement: 'SELECT id, body FROM notes' }
    * waitForText(t('sql-cell-0-body'), 'first note')
    * match text(t('sql-cell-0-body')) == 'first note'
    * waitForText(t('sql-row-count'), '1 row')
    * match text(t('sql-row-count')) == '1 row'
    # As a user I expect the rows within 2,588 ms of running the statement: ceil(5 x 517.6 ms), test_sql_runs_a_statement_as_the_app
    * eval within(started, 2588)

  @ac-4 @ac-022-4
  Scenario: The SQL page runs a statement as my app, not as the platform
    * def sql = call read('support/notes-app.feature')
    * driver sql.page
    * def started = now()
    * call read('support/run-statement.feature') { statement: 'SELECT current_user AS who' }
    * waitFor(t('sql-cell-0-who'))
    * def who = text(t('sql-cell-0-who'))
    * match who != 'postgres'
    * match who contains sql.app.replace('-', '_')
    # As a user I expect the answer within 2,588 ms of running the statement: the SQL page's budget, ceil(5 x 517.6 ms)
    * eval within(started, 2588)

  @ac-4 @ac-022-4
  Scenario: A statement that fails shows its error on the SQL page
    * def sql = call read('support/notes-app.feature')
    * driver sql.page
    * def started = now()
    * call read('support/run-statement.feature') { statement: 'SELECT * FROM no_such_table' }
    * waitFor(t('sql-error'))
    # As a user I expect to see the error within 2,588 ms of running the statement: the SQL page's budget, ceil(5 x 517.6 ms)
    * eval within(started, 2588)

  @ac-4 @ac-022-4
  Scenario: Picking a table on the SQL page fills in a statement to read it
    * def sql = call read('support/notes-app.feature')
    * driver sql.page
    * waitFor(t('table-notes')).click()
    * match value(t('sql-statement')) == 'select * from "notes" limit 100'
