@story-045
Feature: Run the same apps in separate namespaces
  As an operator
  I want to deploy an app into a namespace
  So that one node can run a production and a development copy of the same apps side by side

  Story: [045 Run the same apps in separate namespaces](../../requirements/stories/045-run-the-same-apps-in-separate-namespaces.md)
  Only criterion 8, the console's, is written here; the others are checked over the API in spec/neocloud/test_045_namespaces.luau.

  Background:
    * def stamp = '' + java.lang.System.nanoTime()
    * def app = 'twin' + stamp
    * def namespace = 'ns' + stamp.substring(stamp.length - 10)
    * def qualified = namespace + '~' + app
    * def prod = 'require("neocloud:http").on_request(function() return "prod copy" end)\n'
    * def dev = 'require("neocloud:http").on_request(function() return "dev copy" end)\n'
    # assigned, so the called feature's `app` stays out of this scope
    * def deployedProd = call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(app)', code: '#(prod)' }
    * def deployedDev = call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(qualified)', code: '#(dev)' }

  @ac-8
  Scenario: The Projects page shows each app's namespace
    * driver nodeUrl + '/console/#/'
    * input(t('projects-search'), app)
    * waitFor(t('project-card-' + qualified))
    * match text(t('project-card-' + qualified + '-open')) == app
    * match text(t('project-card-' + qualified + '-namespace')) == namespace
    * waitFor(t('project-card-' + app))
    # this node gives the namespace no listener of its own: once the console knows that, Open is the main listener's path
    * waitUntil("document.querySelector('[data-testid=\"project-card-" + qualified + "-launch\"]').getAttribute('href') == '/apps/" + qualified + "/'")
    * waitUntil("document.querySelector('[data-testid=project-card-" + app + "-namespace]') == null")

  @ac-8
  Scenario: I open a namespaced app's pages by its qualified name
    * driver nodeUrl + '/console/#/'
    * input(t('projects-search'), app)
    * waitFor(t('project-card-' + qualified + '-open')).click()
    * waitFor(t('overview-page'))
    * waitUntil("location.hash == '#/p/" + qualified + "'")
    * clear(t('try-it-path'))
    * input(t('try-it-path'), '/')
    * click(t('try-it-send'))
    * waitForText(t('try-it-response'), 'dev copy')
    * match text(t('try-it-response')) == 'dev copy'
