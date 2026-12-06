// Read by every feature, API and console. The nodes under test are started by run.sh; this only reads where they are.
// Nothing here starts a process.
function fn() {
  var env = function (name) {
    var value = java.lang.System.getenv(name);
    if (!value) karate.fail(name + ' is not set: run the features with crates/neocloud/features/run.sh');
    return value;
  };
  // The console's features drive Chrome over the DevTools protocol: headless unless KARATE_HEADED is set. Where Chrome
  // is, and its extra flags, come from KARATE_CHROME_EXECUTABLE and KARATE_CHROME_ARGS (read by Karate itself).
  karate.configure('driver', { type: 'chrome', headless: !java.lang.System.getenv('KARATE_HEADED'), timeout: 20000 });
  return {
    onImage: env('NEOCLOUD_FEATURE_TARGET') === 'image',  // the nodes are containers of a neocloud image, not a local binary
    nodeName: env('NEOCLOUD_FEATURE_NODE_NAME'),
    nodeUrl: env('NEOCLOUD_FEATURE_NODE_URL'),  // a single node with an open control API
    authUrl: env('NEOCLOUD_FEATURE_AUTH_URL'),  // a node that requires an API token and has a cluster key
    authToken: env('NEOCLOUD_FEATURE_AUTH_TOKEN'),
    // The only way a feature finds an element: its data-testid (the console's README, "Test ids"). Text is asserted, never searched for.
    t: function (id) { return '[data-testid="' + id + '"]'; }
  };
}
