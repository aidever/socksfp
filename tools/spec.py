"""Generate the embedded OpenAPI contract. Run from socksfp/."""
import json
import tomllib
from pathlib import Path

text = {'type': 'string'}
number = {'type': 'integer', 'minimum': 0, 'format': 'int64'}
identifier = dict(number, minimum=1)
flag = {'type': 'boolean'}
obj = {'type': 'object'}


def ref(name):
    return {'$ref': '#/components/schemas/' + name}


def record(props, *required, strict=True):
    schema = dict(obj, properties=props, additionalProperties=not strict)
    if required:
        schema['required'] = list(required)
    return schema


def array(items):
    return {'type': 'array', 'items': items}


common = dict(name=text, external_id={'type': ['string', 'null']}, enabled=flag, metadata=obj, note=text)
limits = dict(quota_bytes=number, cycle={'enum': ['monthly', 'daily', 'never']},
              max_connections=number, up_mbps=number, down_mbps=number)
egress = dict(common, **limits, interface=text, local_ip=text, public_ip={'type':['string','null']},
              capacity=identifier, pool=text)
sub = dict(common, **limits, allow_udp=flag, allow_from=text, expires_at=number)
profile = dict(type='string', enum=['windows','apple','android','linux'],
               description='TCP SYN profile selected by the SOCKS5 account. The apple value represents the shared iOS / macOS profile.')
account = dict(username=text, password=text, profile=profile)
order = dict(sub, carry_bytes=number, user=ref('CreateUser'), user_id=identifier, pool=text,
             mode={'enum':['exclusive','shared']}, egress_id=identifier, legacy=ref('Legacy'))
read = dict(id=identifier, version=identifier, created_at=number, updated_at=number)
usage = dict(up=number, down=number, used_bytes=number, limit_bytes=number, period=number, state=text)
result = dict(id=number, event=text, replayed=flag)
key = dict(name=text, scope={'enum':['read', 'operator']})
schemas = {
    'CreateUser': record(common,'name'), 'CreateEgress':record(egress,'name','interface','local_ip'),
    'Legacy':record(account,*account),
    'CreateSubscription':dict(record(order),allOf=[
        {'oneOf':[{'required':['user']},{'required':['user_id']}]},
        {'oneOf':[{'required':['egress_id']},{'required':['pool']}]}
    ]),
    'User':record(dict(common,**read),strict=False),
    'Egress':record(dict(egress,**read,**usage,occupied=number),strict=False),
    'Subscription':record(dict(sub,**read,**usage,user_id=identifier,egress_id=identifier),strict=False),
    'Account':record(dict(id=identifier, username=text, profile=profile, enabled=flag,subscription_id=identifier),strict=False),
    'Credential':record(dict(account,enabled=flag,id=identifier),*account,strict=False),
    'Result':record(result,'id',strict=False),
    'Provisioned':record(dict(result,subscription=ref('Subscription'),accounts=array(ref('Credential')),
                               listen=array(text),advertised=text),'id',strict=False),
    'Event':record(dict(id=identifier, kind=text, at=number,actor=text,resource_id=number,
                        data=obj,delivery=text,attempts=number),strict=False),
    'Error':record({'error':text},'error')
}
paths = {}


def op(method, route, title, body=None, response=None, role='read', params=None):
    name = method.lower()+'_'+'_'.join(p.strip('{}') for p in route.split('/'))
    query = list(params or [])
    if '{id}' in route:
        query.append({'in':'path','name':'id','required':True,'schema':identifier})
    if method!='GET':
        query.append({'in':'header','name':'Idempotency-Key','schema':dict(text,maxLength=160),
                      'required':route.endswith(('/renew','/topup'))})
    success = {'application/json':{'schema': response or ref('Result')}}
    error = {'application/json':{'schema':ref('Error')}}
    endpoint = dict(summary=title, operationId=name, description=f'最低权限 {role}。', parameters=query,
                    responses={'200':dict(description='成功',content=success),
                               'default':dict(description='错误',content=error)})
    if body is not None:
        endpoint['requestBody']=dict(required=True,content={'application/json':{'schema':body}})
    paths.setdefault('/'+route,{})[method.lower()]=endpoint


def query(name, schema):
    return [dict(name=name,schema=schema,**{'in':'query'})]


for route, title, name, fields in [
    ('users','用户','User',common),('egresses','出口','Egress',egress),
    ('subscriptions','订阅','Subscription',sub),('accounts','账号','Account',{})
]:
    op('GET',route,title+'列表',response=array(ref(name)),
       params=query('external_id',text) if fields else None)
    op('GET',route+'/{id}',title+'详情',response=ref(name))
    if fields:
        role='admin' if name=='Egress' else 'operator'
        op('POST',route,'创建'+title,ref('Create'+name),ref('Provisioned') if name=='Subscription' else None,role)
        op('PATCH',route+'/{id}','修改'+title,record(dict(fields,version=identifier)),role=role)
        if name!='Subscription':
            op('DELETE',route+'/{id}','删除未关联的'+title,role=role)
        if name!='User':
            op('GET',route+'/{id}/usage',title+'本期用量',response=ref(name))
op('GET','subscriptions/{id}/credentials','读取当前四个凭据',
   response=record(dict(accounts=array(ref('Credential')),listen=array(text),advertised=text)),role='operator')
for suffix,title in [('renew','续期'),('topup','当期加量'),('transfer','换出口'),('suspend','暂停'),
                     ('resume','恢复'),('release','永久释放'),('rotate','整组重置密码')]:
    body={'renew':record(dict(days=identifier,version=identifier),'days'),
          'topup':record(dict(bytes=identifier,version=identifier),'bytes'),
          'transfer':record(dict(egress_id=identifier,pool=text,mode=text,version=identifier))
          }.get(suffix,record(dict(version=identifier)))
    op('POST','subscriptions/{id}/'+suffix,title,body,role='operator')
for suffix,title in [('enable','启用'),('disable','停用'),('rotate','重置密码')]:
    op('POST','accounts/{id}/'+suffix,title+'单个账号',role='operator')
op('GET','egresses/available','可分配出口',response=array(ref('Egress')))
op('GET','connections','在线连接',response=array(obj))
op('DELETE','connections/{id}','断开连接',role='admin')
op('GET','traffic','按小时统计，UTC 秒',params=query('hours',number),response=array(obj))
op('GET','events','事件列表',params=query('after',number),response=array(ref('Event')))
op('POST','events/{id}/retry','补发事件',role='admin')
op('GET','keys','密钥列表',response=array(obj),role='admin')
op('POST','keys','创建密钥，令牌只展示一次',record(key,'name','scope'),
   record(dict(result,result=record({'token':text})),strict=False),'admin')
op('DELETE','keys/{id}','吊销密钥',role='admin')
op('POST','import/preview','预检并回滚',record({'orders':array(ref('CreateSubscription'))},'orders'),record({'orders':array(obj)}),'admin')
op('POST','import','原子导入 1–200 份订阅',
   record({'orders':dict(array(ref('CreateSubscription')), minItems=1,maxItems=200)},'orders'),role='admin')
for path,title in [('system/health','节点状态'),('system/capacity','可用容量'),('snapshot','管理面板快照')]:
    op('GET',path,title,response=obj)
version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
spec = dict(openapi='3.1.0',info=dict(title='socksfp',version=version,
            license=dict(name='MITNC-1.0',url='https://github.com/aidever/socksfp/blob/main/LICENSE'),
            description='SOCKS5 account and TCP fingerprint profile management API. Each subscription provides Windows, iOS / macOS, Android and Linux accounts on one egress IP. Replace the base URL with the private management endpoint of your node.'),servers=[{'url':'/api/v1'}],
            security=[{'bearer':[]}],paths=paths,components=dict(schemas=schemas,
            securitySchemes={'bearer':{'type':'http','scheme':'bearer'}}))
Path('docs/openapi.json').write_text(json.dumps(spec,ensure_ascii=False,indent=2)+'\n')
