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
    * def ns = 'ns' + stamp.substring(stamp.length - 10)
    * def qualified = ns + '~' + app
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
    * match text(t('project-card-' + qualified + '-namespace')) == ns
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

  @ac-8
  Scenario: A namespaced app opens on its namespace's listener, and its absolute links stay there
    # the open node serves the `namespace` of karate-config.js on a listener of its own, reached at `namespaceUrl`
    * def site = 'site' + stamp
    * def code = function(who) { return read('apps/site.luau').split('WHO').join(who).split('APP').join(site) }
    * def deployedSite = call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(site)', code: '#(code("prod"))' }
    * def deployedDevSite = call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(namespace + "~" + site)', code: '#(code("dev"))' }
    * driver nodeUrl + '/console/#/'
    * input(t('projects-search'), site)
    * def launch = namespaceUrl + '/apps/' + site + '/'
    * waitUntil("document.querySelector('[data-testid=\"project-card-" + namespace + "~" + site + "-launch\"]').getAttribute('href') == '" + launch + "'")
    * driver launch
    * waitFor(t('site-link')).click()
    * waitForText(t('site-next'), 'dev next')
    * match text(t('site-next')) == 'dev next'

  @ac-8
  Scenario: A namespaced app with no public URL opens over HTTP at its listener's port on the console's host
    * def site = 'plain' + stamp
    * def code = function(who) { return read('apps/site.luau').split('WHO').join(who).split('APP').join(site) }
    * def deployedSite = call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(site)', code: '#(code("prod"))' }
    * def deployedPlainSite = call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(plainNamespace + "~" + site)', code: '#(code("dev"))' }
    * driver nodeUrl + '/console/#/'
    * input(t('projects-search'), site)
    * def launch = 'http://127.0.0.1:' + plainPort + '/apps/' + site + '/'
    * waitUntil("document.querySelector('[data-testid=\"project-card-" + plainNamespace + "~" + site + "-launch\"]').getAttribute('href') == '" + launch + "'")
    * driver launch
    * waitFor(t('site-link')).click()
    * waitForText(t('site-next'), 'dev next')
    * match text(t('site-next')) == 'dev next'

  @ac-8
  Scenario: An app's imports link to the apps of its own namespace
    * def provider = 'tools' + stamp
    * def consumer = 'reader' + stamp
    * def providerCode = 'require("neocloud:http").on_request(function() return "ok" end)\n'
    * def shared = { resources: { kv: { registry: { share: '*' } } }, apis: ['neocloud:http'] }
    * def deployedTools = call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(namespace + "~" + provider)', code: '#(providerCode)', extra: '#(shared)' }
    * def allowlist = { resource_allowlist: ['#("kv://" + provider + "/registry")'] }
    * def deployedReader = call read('../../features/support/deploy.feature') { url: '#(nodeUrl)', app: '#(namespace + "~" + consumer)', extra: '#(allowlist)' }
    * driver nodeUrl + '/console/#/p/' + namespace + '~' + consumer
    * def owner = t('resource-import-kv-' + provider + '-registry-owner')
    * waitFor(owner)
    * match attribute(owner, 'href') == '#/p/' + namespace + '~' + provider
    * match text(owner) == provider

