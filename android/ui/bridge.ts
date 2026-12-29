import {plan,diagnosticPlan} from "./plan"
import type {Obj} from "./nodes"
const callbacks=new Map<string,{resolve:(value:any)=>void,reject:(e:Error)=>void,sink?:Channel<Obj>}>()
let seq=0
;(window as any).nexusReply=(id:string,data:string,error:string)=>{
 const job=callbacks.get(id)
 if(!job)return
 callbacks.delete(id)
 try{if(error)job.reject(new Error(error));else job.resolve(JSON.parse(data))}catch(e){job.reject(new Error("无效响应"))}
}
;(window as any).nexusEvent=(id:string,data:string)=>{
 callbacks.get(id)?.sink?.onmessage?.(JSON.parse(data))
}
export async function api(op:string,d:any=null,sink?:Channel<Obj>):Promise<any>{
 if(op==="selfTest")d=diagnosticPlan(d?.compactWorld===true)
 if(["probe","start","probe_exit"].includes(op))d=plan(d,op!=="start")
 return dispatch(op,JSON.stringify(d),sink)
}
export function saveProfile(json:string){return dispatch("save",json)}
function dispatch(op:string,json:string,sink?:Channel<Obj>):Promise<any>{
 const key=String(++seq)
 return new Promise((resolve,reject)=>{
  callbacks.set(key,{resolve,reject,sink})
  try{(window as any).NexusMobile.request(key,op,json)}
  catch(e){callbacks.delete(key);reject(e)}
 })
}
export class Channel<T>{onmessage?:(v:T)=>void}
export async function invoke<T>(name:string,args:Obj):Promise<T>{
 const {sink,...other}=args
 return api(name,other.d??other,sink)
}
