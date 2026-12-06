@story-037
Feature: Check that a node is healthy
  As a platform engineer
  I want a health address and a description of how a node is set up
  So that a load balancer can use it and I can see what the node is running with

  Story: [037 Check that a node is healthy](../../requirements/stories/037-check-that-a-node-is-healthy.md)
  Only criterion 4, the console's sign-in, is written here; the others are checked over the API in ../../features.

  Background:
    * def app = 'guarded' + java.lang.System.nanoTime()
    * def bearer = { Authorization: '#("Bearer " + authToken)' }
    * call read('../../features/support/deploy.feature') { url: '#(authUrl)', app: '#(app)', headers: '#(bearer)' }

  @ac-4
  Scenario: I open the console and am asked to sign in
    * driver authUrl + '/console/#/'
    * waitFor(t('token-dialog'))
    * waitForText(t('site-header-cluster-status'), 'Unreachable')
    * url authUrl
    * path 'api', 'apps'
    * method get
    * status 401

  @ac-4
  Scenario: A wrong token is refused and I am asked again
    * driver authUrl + '/console/#/'
    * waitFor(t('token-dialog'))
    * input(t('token-input'), 'not-the-token')
    * click(t('token-save'))
    * waitFor(t('token-dialog'))

  @ac-4
  Scenario: The right token opens the console
    * driver authUrl + '/console/#/'
    * waitFor(t('token-dialog'))
    * input(t('token-input'), authToken)
    * click(t('token-save'))
    * waitForText(t('site-header-cluster-status'), 'ready')
    * waitUntil("document.querySelector('[data-testid=token-dialog]') == null")
    * input(t('projects-search'), app)
    * waitFor(t('project-card-' + app))
