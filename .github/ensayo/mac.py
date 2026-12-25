p='crates/organizador-core/tests/clasificacion.rs'; s=open(p,encoding='utf-8').read()
a=s.index("    // No todos los sistemas la guardan: Wine contesta la de modificación."); b=s.index("    let p = plan(", a)
s=s[:a]+'''    // No todos los sistemas la guardan: Wine contesta la de modificación, y macOS la atrasa
    // si se pone una de modificación anterior.
    let anio = |n: &str| {
        let creado = fs::metadata(c.join(n)).unwrap().created().ok();
        match creado.map(|t| chrono::DateTime::<Local>::from(t).year()) {
            Some(a) if a == hoy.year() => a.to_string(),
            _ => "Sin fecha".to_string(),
        }
    };
'''+s[b:]
for n in ("del zip","del futuro"):
    v=f'format!("PDF/{{anio}}/{n}.pdf")'; assert s.count(v)==1
    s=s.replace(v, f'format!("PDF/{{}}/{n}.pdf", anio("{n}.pdf"))')
open(p,'w',encoding='utf-8').write(s)
