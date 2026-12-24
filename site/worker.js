// One address for the site: http:// and www. both redirect to https://hindsighthq.app, so search engines don't see copies of it.
// Everything else is the static files. Local dev (localhost) is left alone.
const HOST = "hindsighthq.app";

export default {
  fetch(request, env) {
    const url = new URL(request.url);
    const ours = url.hostname === HOST || url.hostname === "www.hindsighthq.app";
    if (ours && (url.protocol === "http:" || url.hostname === "www.hindsighthq.app")) {
      return Response.redirect(`https://${HOST}${url.pathname}${url.search}`, 301);
    }
    return env.ASSETS.fetch(request);
  },
};
