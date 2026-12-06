@ignore
Feature: An app with a notes table, and its SQL page (called by the SQL scenarios, never run on its own)

  Scenario: Deploy and seed
    * def app = 'sql' + java.lang.System.nanoTime()
    * call read('../../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(app)', code: '#(read("../apps/notes.luau"))', apis: ['neocloud:http', 'neocloud:sql'] }
    * url nodeUrl
    * path 'apps', app, 'sql'
    * method get
    * match response == 'created'
    * def page = nodeUrl + '/console/#/p/' + app + '/sql'
