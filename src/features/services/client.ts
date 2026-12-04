import {invoke} from '@tauri-apps/api/core';
import type {ServicesClient} from './types';
export const servicesClient:ServicesClient={open:id=>invoke('service_open',{id}),list:()=>invoke('service_list'),providers:()=>invoke('service_providers'),provision:input=>invoke('service_provision',{input}),action:(id,action)=>invoke('service_action',{id,action}),logs:id=>invoke('service_logs',{id})};
