const fs = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const context = {window: {EngiViews: {}}};
vm.runInNewContext(fs.readFileSync('src/web/components/script-options.js', 'utf8'), context);
const build = (schema, state, kind='python') => JSON.parse(JSON.stringify(context.window.EngiViews.scriptLaunchModel({path:'test.py',kind,launch:schema}, state)));
const value = (id, flags, extra={}) => ({id,flags,name:flags[0]||id,takesValue:true,minValues:1,maxValues:1,command:[],choices:[],...extra});
const schema = {commandRequired:true,commands:[{path:['db','migrate']}],options:[
 value('mode',['--mode'],{choices:['fast','safe'],defaultValue:'safe'}),
 value('file',[],{name:'file',required:true,command:['db','migrate']}),
 value('count',['--count'],{valueType:'int',command:['db','migrate']}),
 value('dry',['--dry-run'],{takesValue:false,minValues:0,maxValues:0,command:['db','migrate']}),
]};
assert.match(build(schema,{}).error,/Choose a command/);
assert.match(build(schema,{command:'db migrate'}).error,/file/);
const state={command:'db migrate',enabled:{mode:true,count:true,dry:true},values:{file:'two words.py',count:'2'}};
assert.deepEqual(build(schema,state).argv,['--mode','safe','db','migrate','two words.py','--count','2','--dry-run']);
assert.match(build(schema,{...state,values:{...state.values,count:'no'}}).error,/integer/);
assert.match(build(schema,{...state,extra:'"unfinished'}).error,/quoted/);
assert.deepEqual(build(schema,{...state,extra:'--literal "$(echo hello)"'}).argv.slice(-2),['--literal','$(echo hello)']);
const repeats={options:[value('tag',['--tag'],{maxValues:null,repeat:true}),value('cache',['--cache'],{takesValue:false,negativeFlag:'--no-cache'})],commands:[]};
assert.deepEqual(build(repeats,{enabled:{tag:true,cache:true},values:{tag:'one "two words"',cache:'false'}}).argv,['--tag','one','--tag','two words','--no-cache']);
assert.deepEqual(build({commands:[{path:['start']}],options:[value('force',['--force'],{takesValue:false})]},{command:'start',enabled:{force:true}},'shell').argv,['start','--force']);
console.log('PASS: launch argv, subcommands, required values, defaults, types, quoted literals, repeat and negative flags');
