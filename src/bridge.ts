import { invoke } from "@tauri-apps/api/core";

// UI 与平台服务之间唯一的调用入口。节点解析与配置模型不依赖 Windows。
export const api = (op: string, data: unknown = null) =>
  invoke<any>("rpc", { op, data });
