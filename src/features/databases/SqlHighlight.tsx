const tokens = /(--[^\n]*|\/\*[\s\S]*?\*\/|'(?:''|[^'])*'|"(?:""|[^"])*"|\b(?:select|from|where|insert|into|values|update|set|delete|create|alter|drop|table|view|schema|index|primary|key|references|not|null|default|returning|limit|offset|order|by|asc|desc|join|on|as|and|or|begin|commit|rollback|explain|with|add|column|if|exists|cascade|true|false)\b|\b\d+(?:\.\d+)?\b)/gi;
export function SqlHighlight({ sql }: { sql: string }) {
 return <>{sql.split(tokens).map((text,index)=>{
  if(index%2===0)return text;
  const kind=text.startsWith('--')||text.startsWith('/*')?'comment':text.startsWith("'")?'string':text.startsWith('"')?'identifier':/^\d/.test(text)?'number':'keyword';
  return <span className={`sql-${kind}`} key={index}>{text}</span>;
 })}{'\n'}</>;
}
