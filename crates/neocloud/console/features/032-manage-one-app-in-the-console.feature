@story-032
Feature: Manage one app in the console
  As an app developer
  I want pages for an app's overview, code, deployments, environment, key-value, SQL, queues and logs
  So that I can run it without the command line

  Story: [032 Manage one app in the console](../../requirements/stories/032-manage-one-app-in-the-console.md)
  Criteria not written here yet are still checked by spec/neocloud/ui.

  @ac-1
  Scenario: I try my app from its overview
    * def app = 'try' + java.lang.System.nanoTime()
    * call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(app)', code: '#(read("apps/pong.luau"))' }
    Given driver nodeUrl + '/console/#/p/' + app
    And waitFor(t('overview-page'))
    And waitFor(t('overview-live-revision'))
    When clear(t('try-it-path'))
    And input(t('try-it-path'), '/')
    And click(t('try-it-send'))
    Then waitForText(t('try-it-status'), '200')
    And match text(t('try-it-status')) == '200'
    And waitForText(t('try-it-response'), 'pong from the app')
    And match text(t('try-it-result')) contains nodeName

  @ac-1
  Scenario: I send a body with a POST from the overview
    * def app = 'post' + java.lang.System.nanoTime()
    * def payload = 'payload-' + java.lang.System.nanoTime()
    * call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(app)', code: '#(read("apps/echo.luau"))' }
    Given driver nodeUrl + '/console/#/p/' + app
    And waitFor(t('overview-page'))
    When select(t('try-it-method'), 'POST')
    And waitFor(t('try-it-body'))
    And input(t('try-it-body'), payload)
    And click(t('try-it-send'))
    Then waitForText(t('try-it-status'), '200')
    And waitForText(t('try-it-response'), payload)
    And match text(t('try-it-response')) == 'POST got ' + payload

  # Criterion 4 names SQL among the pages; Environment, Key-value, Queues and Logs are still in spec/neocloud/ui.
  @ac-4 @ac-022-4
  Scenario: I read my app's rows on the SQL page
    * def sql = call read('support/notes-app.feature')
    * driver sql.page
    * waitFor(t('table-notes'))
    * call read('support/run-statement.feature') { statement: 'SELECT id, body FROM notes' }
    * waitForText(t('sql-cell-0-body'), 'first note')
    * match text(t('sql-cell-0-body')) == 'first note'
    * waitForText(t('sql-row-count'), '1 row')
    * match text(t('sql-row-count')) == '1 row'

  @ac-4 @ac-022-4
  Scenario: The SQL page runs a statement as my app, not as the platform
    * def sql = call read('support/notes-app.feature')
    * driver sql.page
    * call read('support/run-statement.feature') { statement: 'SELECT current_user AS who' }
    * waitFor(t('sql-cell-0-who'))
    * def who = text(t('sql-cell-0-who'))
    * match who != 'postgres'
    * match who contains sql.app.replace('-', '_')

  @ac-4 @ac-022-4
  Scenario: A statement that fails shows its error on the SQL page
    * def sql = call read('support/notes-app.feature')
    * driver sql.page
    * call read('support/run-statement.feature') { statement: 'SELECT * FROM no_such_table' }
    * waitFor(t('sql-error'))

  @ac-4 @ac-022-4
  Scenario: Picking a table on the SQL page fills in a statement to read it
    * def sql = call read('support/notes-app.feature')
    * driver sql.page
    * waitFor(t('table-notes')).click()
    * match value(t('sql-statement')) == 'select * from "notes" limit 100'

  @ac-6
  Scenario: I deploy the package I selected for an existing app
    * def app = 'package' + java.lang.System.nanoTime()
    * def updated = 'pong from the uploaded package'
    * call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(app)', code: '#(read("apps/pong.luau"))' }
    Given driver nodeUrl + '/console/#/p/' + app + '/deployments'
    And waitFor(t('deployments-page'))
    And waitFor(t('deployments-package-file'))
    * def chooseFile =
    """
    (() => {
    const data = new DataTransfer();
    data.items.add(new File(['local http = require("neocloud:http"); http.on_request(function() return "pong from the uploaded package" end)'], 'updated.luau'));
    _.files = data.files;
    _.dispatchEvent(new Event('change', { bubbles: true }));
    })()
    """
    When script(t('deployments-package-file'), chooseFile)
    And input(t('deployments-package-label'), 'from package')
    And click(t('deployments-package-submit'))
    Then waitForText(t('deployments-page-notice'), 'Live as')
    When url nodeUrl + '/apps/' + app + '/'
    And method get
    Then status 200
    And match response == updated
