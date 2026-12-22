// Cache only the public interface. Sessions, records and telemetry always use the network.
const cacheName="fisheries-shell-11";
const assets=["/","/app.webmanifest","/icon-192.png","/icon-512.png",
  "/styles.css","/field.css","/help.js","/template-assets/fonts.css","/template-assets/smarthr.css",
  "/template-assets/tabler-icons.woff2",...["400","500","600"].map(w=>"/template-assets/instrument-sans-"+w+"-normal.woff2"),
  ...["erp","enterprise","commerce","finance","monitoring","onboarding","management","qr","farm","insights","field","account","app"].map(name=>"/"+name+".js")];
self.addEventListener("install",event=>event.waitUntil(caches.open(cacheName).then(cache=>cache.addAll(assets))));
self.addEventListener("activate",event=>event.waitUntil(caches.keys().then(names=>Promise.all(names.filter(n=>n.startsWith("fisheries-shell-")&&n!==cacheName).map(n=>caches.delete(n))))));
self.addEventListener("fetch",event=>{
  const url=new URL(event.request.url);
  if(event.request.method!=="GET"||url.origin!==self.location.origin||!assets.includes(url.pathname))return;
  event.respondWith((async()=>{
    const cache=await caches.open(cacheName);
    try{
      const response=await fetch(event.request);
      if(response.ok&&!response.redirected)await cache.put(url.pathname,response.clone()).catch(()=>{});
      return response;
    }catch{
      return await cache.match(url.pathname)||Response.error();
    }
  })());
});
