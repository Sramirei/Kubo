import {invoke} from '@tauri-apps/api/core';
import type {AgentsClient} from './types';
export const agentsClient:AgentsClient={
 snapshot:()=>invoke('mcp_snapshot'),enable:enabled=>invoke('mcp_enable',{enabled}),available:()=>invoke('mcp_available'),create:input=>invoke('mcp_create',{input}),revoke:id=>invoke('mcp_revoke',{id}),configuration:id=>invoke('mcp_configuration',{id}),proposal:(id,open)=>invoke('mcp_proposal',{id,open}),plan:(id,approve,remember)=>invoke('mcp_plan',{id,approve,remember}),
};
