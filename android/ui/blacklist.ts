export type AppItem={pkg:string;label:string;system?:boolean;uid?:number;shared?:boolean;helper?:boolean;enabled?:boolean};

// Use the full launcher snapshot, never a search result or the current page.
// Extra service rows are for resolving named packages and UID conflicts only.
export function invertBlacklist(items:AppItem[],current:ReadonlySet<string>,source:ReadonlySet<string>){
  const available=items.filter(a=>a.enabled!==false);
  const unavailable=items.filter(a=>a.enabled===false&&!a.helper);
  const known=new Set(available.map(a=>a.pkg));
  const missing=[...source].filter(pkg=>!known.has(pkg));
  const keepUids=new Set(available.filter(a=>source.has(a.pkg)).map(a=>a.uid));
  const vpn:AppItem[]=[], direct:AppItem[]=[];
  const next=new Set<string>();
  for(const a of available){
    if(a.helper&&!current.has(a.pkg)&&!source.has(a.pkg))continue;
    if(source.has(a.pkg)||(a.uid!==undefined&&keepUids.has(a.uid)))vpn.push(a);
    else{direct.push(a);next.add(a.pkg)}
  }
  // The picker must get explicit consent before replacing any stale exclusions.
  const unresolved=[...current].filter(pkg=>!known.has(pkg));
  return {vpn,direct,next,missing,unresolved,unavailable};
}
