use jni::errors::Result as JResult;
use jni::objects::{GlobalRef, JClass, JObject, JObjectArray, JString, JValue};
use jni::{JNIEnv, JavaVM};

pub struct Ctx {
    vm: JavaVM,
    obj: GlobalRef,
}

fn load<'a>(env: &mut JNIEnv<'a>, ctx: &JObject) -> JResult<JClass<'a>> {
    let loader = env
        .call_method(ctx, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let name = env.new_string("dev.archisdead.p4sence.PresenceService")?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    Ok(JClass::from(class))
}

impl Ctx {
    pub fn new(vm: JavaVM, obj: GlobalRef) -> Ctx {
        Ctx { vm, obj }
    }

    fn run<T>(
        &self,
        f: impl for<'a> FnOnce(&mut JNIEnv<'a>, &JObject<'a>, &JClass<'a>) -> JResult<T>,
    ) -> Option<T> {
        let mut guard = self.vm.attach_current_thread().ok()?;
        let env: &mut JNIEnv = &mut guard;
        let obj: &JObject = self.obj.as_obj();
        let res = match load(env, obj) {
            Ok(class) => f(env, obj, &class),
            Err(e) => Err(e),
        };
        match res {
            Ok(v) => Some(v),
            Err(_) => {
                let _ = env.exception_clear();
                None
            }
        }
    }

    fn void(&self, name: &str) {
        self.run(|env, ctx, class| {
            env.call_static_method(
                class,
                name,
                "(Landroid/content/Context;)V",
                &[JValue::Object(ctx)],
            )?;
            Ok(())
        });
    }

    fn flag(&self, name: &str) -> bool {
        self.run(|env, ctx, class| {
            env.call_static_method(
                class,
                name,
                "(Landroid/content/Context;)Z",
                &[JValue::Object(ctx)],
            )?
            .z()
        })
        .unwrap_or(false)
    }

    pub fn foreground(&self, window_ms: i64) -> Option<String> {
        self.run(|env, ctx, class| {
            let v = env
                .call_static_method(
                    class,
                    "foreground",
                    "(Landroid/content/Context;J)Ljava/lang/String;",
                    &[JValue::Object(ctx), JValue::Long(window_ms)],
                )?
                .l()?;
            if v.is_null() {
                return Ok(None);
            }
            let js = JString::from(v);
            let s: String = env.get_string(&js)?.into();
            Ok(Some(s))
        })
        .flatten()
    }

    pub fn apps(&self) -> Vec<(String, String)> {
        self.run(|env, ctx, class| {
            let o = env
                .call_static_method(
                    class,
                    "apps",
                    "(Landroid/content/Context;)[Ljava/lang/String;",
                    &[JValue::Object(ctx)],
                )?
                .l()?;
            let arr = JObjectArray::from(o);
            let n = env.get_array_length(&arr)?;
            let mut out = Vec::new();
            for i in 0..n {
                let e = env.get_object_array_element(&arr, i)?;
                let js = JString::from(e);
                let line: String = env.get_string(&js)?.into();
                if let Some((label, pkg)) = line.split_once('\t') {
                    out.push((label.to_string(), pkg.to_string()));
                }
                env.delete_local_ref(js)?;
            }
            Ok(out)
        })
        .unwrap_or_default()
    }

    pub fn granted(&self) -> bool {
        self.flag("granted")
    }

    pub fn discord(&self) -> bool {
        self.flag("discord")
    }

    pub fn open_usage(&self) {
        self.void("openUsage");
    }

    pub fn battery(&self) {
        self.void("battery");
    }

    pub fn notif(&self) {
        self.void("notif");
    }

    pub fn begin(&self) {
        self.void("begin");
    }

    pub fn end(&self) {
        self.void("end");
    }
}
