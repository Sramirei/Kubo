import {test} from 'node:test';import assert from 'node:assert/strict';import {verifyIdentity} from '../release-identity.mjs';
const sha='a'.repeat(40),other='b'.repeat(40);
test('a same-version draft from another commit cannot receive assets',()=>{assert.throws(()=>verifyIdentity(sha,{isDraft:true,targetCommitish:other},null));assert.throws(()=>verifyIdentity(sha,{isDraft:true,targetCommitish:sha},other));});
test('only the exact unpublished commit may be reused',()=>{verifyIdentity(sha,null,null);verifyIdentity(sha,{isDraft:true,targetCommitish:sha},sha);assert.throws(()=>verifyIdentity(sha,{isDraft:false,targetCommitish:sha},sha));});
