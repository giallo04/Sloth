forma 1.2;

meta {
    title: "Giara dell'Avidita (Pot of Greed) - Sculpt Replica",
    intent: "Replica scultorea organica fedele al riferimento in ogni dettaglio",
    author: "Forma 1.2"
};

process {
    material: "pla",
    printer: "bambu-x1c",
    quality: "fine",
    nozzle: 0.2mm
};

// ============================================================================
// FUNZIONI MATEMATICHE E GEOMETRICHE PER ADERENZA ORGANICA ALLA SUPERFICIE
// ============================================================================

// Raggio esterno esatto del vaso verde in funzione della quota Z
fn raggio_vaso(z: Length) -> Length {
    if z <= 15mm {
        25.0mm + (z - 6.0mm) * 0.85
    } else if z <= 38mm {
        32.65mm + (z - 15.0mm) * 0.515
    } else if z <= 56mm {
        44.5mm - (z - 38.0mm) * 0.14
    } else if z <= 76mm {
        41.98mm - (z - 56.0mm) * 0.50
    } else if z <= 80mm {
        31.98mm - (z - 76.0mm) * 0.37
    } else {
        30.5mm - (z - 80.0mm) * 0.28
    }
}

// Coordinata Y sulla pelle frontale (-Y) del vaso per ogni (x, z)
fn pelle_y(x: Length, z: Length, offset_out: Length = 0mm) -> Length {
    let r = raggio_vaso(z) + offset_out;
    let r2 = r * r;
    let x2 = x * x;
    if x2 >= r2 - 4mm2 {
        -2.0mm
    } else {
        -sqrt(r2 - x2)
    }
}

fn profilo_organico(w: Length, h: Length) -> Shape2 {
    round2(rect([w, h], align: "center"), min(w, h) * 0.42)
}

fn dente_organico(w: Length, h: Length, d: Length) -> Solid {
    let base = rounded_box([w, d, h], r: min(w, min(h, d)) * 0.38, align: "center");
    let colletto = rounded_box([w * 0.88, d * 0.90, h * 0.5], r: min(w, d) * 0.3, align: "center")
        .move([0mm, 0.4mm, h * 0.18]);
    union([base, colletto])
}

// ============================================================================
// 1. CORPO PRINCIPALE VERDE (VASO + VOLTO ORGANICO SCOLPITO)
// ============================================================================

fn build_corpo_verde() -> Solid {
    // Rivoluzione del profilo principale (pancia bassa e larga, collo conico cavo)
    let prof_vaso = polygon([
        [0mm, 6.0mm],
        [25.0mm, 6.0mm],
        [32.65mm, 15.0mm],
        [44.5mm, 38.0mm],
        [43.8mm, 47.0mm],
        [41.98mm, 56.0mm],
        [31.98mm, 76.0mm],
        [30.5mm, 80.0mm],
        [25.4mm, 98.0mm],
        [20.2mm, 98.0mm],
        [24.5mm, 80.0mm],
        [27.5mm, 72.0mm],
        [34.5mm, 54.0mm],
        [34.5mm, 34.0mm],
        [23.0mm, 16.0mm],
        [0mm, 16.0mm]
    ]);
    let vaso_base = revolve(prof_vaso);

    // Pieghe verticali organiche ai lati delle guance
    let piega_sx = sweep(
        profilo_organico(4.8mm, 3.6mm),
        spline([
            [-36.5mm, pelle_y(-36.5mm, 62.0mm, 0.6mm), 62.0mm],
            [-40.5mm, pelle_y(-40.5mm, 46.0mm, 0.8mm), 46.0mm],
            [-38.5mm, pelle_y(-38.5mm, 30.0mm, 0.5mm), 30.0mm]
        ], segments: 18),
        scale: 0.6
    );
    let piega_dx = mirror(piega_sx, [1, 0, 0]);

    // Bulbi oculari socchiusi: rilievo dolce e piatto integrato nella pelle
    let occhio_sx = scale(sphere(d: 18.0mm), [1.08, 0.26, 0.86])
        .rotate([0deg, 0deg, 22deg])
        .move([-15.5mm, pelle_y(-15.5mm, 63.5mm, 0.2mm), 63.5mm]);
    let occhio_dx = mirror(occhio_sx, [1, 0, 0]);

    // Pieghe palpebrali superiori e inferiori (creano l'espressione ridente)
    let ruga_occhio_sup_sx = sweep(
        profilo_organico(3.4mm, 2.6mm),
        spline([
            [-7.5mm, pelle_y(-7.5mm, 63.5mm, 0.8mm), 63.5mm],
            [-15.5mm, pelle_y(-15.5mm, 67.2mm, 1.0mm), 67.2mm],
            [-23.5mm, pelle_y(-23.5mm, 63.0mm, 0.6mm), 63.0mm]
        ], segments: 16),
        scale: 0.55
    );
    let ruga_occhio_inf_sx = sweep(
        profilo_organico(3.6mm, 2.4mm),
        spline([
            [-8.5mm, pelle_y(-8.5mm, 60.0mm, 0.6mm), 60.0mm],
            [-16.0mm, pelle_y(-16.0mm, 59.2mm, 0.8mm), 59.2mm],
            [-23.0mm, pelle_y(-23.0mm, 60.5mm, 0.5mm), 60.5mm]
        ], segments: 16),
        scale: 0.55
    );
    let ruga_occhio_sup_dx = mirror(ruga_occhio_sup_sx, [1, 0, 0]);
    let ruga_occhio_inf_dx = mirror(ruga_occhio_inf_sx, [1, 0, 0]);

    // Ciuffi/sopracciglia aggrottate con doppia punta organica sopra gli occhi
    let sopracciglio_sx = sweep(
        profilo_organico(4.2mm, 3.2mm),
        spline([
            [-5.0mm, pelle_y(-5.0mm, 69.0mm, 0.8mm), 69.0mm],
            [-13.5mm, pelle_y(-13.5mm, 73.2mm, 1.1mm), 73.2mm],
            [-24.0mm, pelle_y(-24.0mm, 71.5mm, 0.6mm), 71.5mm]
        ], segments: 18),
        scale: 0.45
    );
    let ciuffo_tempia_sx = sweep(
        profilo_organico(3.2mm, 2.4mm),
        spline([
            [-16.0mm, pelle_y(-16.0mm, 71.8mm, 0.8mm), 71.8mm],
            [-22.5mm, pelle_y(-22.5mm, 69.2mm, 0.9mm), 69.2mm],
            [-26.5mm, pelle_y(-26.5mm, 67.5mm, 0.4mm), 67.5mm]
        ], segments: 12),
        scale: 0.35
    );
    let sopracciglio_dx = mirror(sopracciglio_sx, [1, 0, 0]);
    let ciuffo_tempia_dx = mirror(ciuffo_tempia_sx, [1, 0, 0]);

    // Naso largo e schiacciato con punta piatta e ali naricali
    let ponte_naso = sweep(
        profilo_organico(6.8mm, 4.4mm),
        spline([
            [0mm, pelle_y(0mm, 65.5mm, 0.8mm), 65.5mm],
            [0mm, pelle_y(0mm, 60.5mm, 1.5mm), 60.5mm],
            [0mm, pelle_y(0mm, 56.0mm, 2.2mm), 56.0mm]
        ], segments: 14)
    );
    let punta_naso = scale(sphere(d: 11.5mm), [1.28, 0.52, 0.68])
        .move([0mm, pelle_y(0mm, 55.8mm, 1.2mm), 55.8mm]);
    let ala_naso_sx = scale(sphere(d: 7.4mm), [1.12, 0.52, 0.68])
        .move([-5.8mm, pelle_y(-5.8mm, 55.2mm, 0.8mm), 55.2mm]);
    let ala_naso_dx = mirror(ala_naso_sx, [1, 0, 0]);

    // Zigomi morbidi raccordati alle guance
    let zigomo_sx = scale(sphere(d: 17.5mm), [1.22, 0.34, 0.65])
        .rotate([0deg, 0deg, 25deg])
        .move([-18.5mm, pelle_y(-18.5mm, 54.0mm, 0.3mm), 54.0mm]);
    let zigomo_dx = mirror(zigomo_sx, [1, 0, 0]);

    // Scavo ampio e profondo della cavita orale
    let scavo_bocca = cutter(
        scale(sphere(d: 52.0mm), [1.22, 0.68, 0.56])
            .move([0mm, -37.0mm, 37.5mm])
    );

    // Scavo delle narici sotto le ali del naso
    let scavo_narice_sx = cutter(sphere(d: 3.4mm).move([-4.6mm, pelle_y(-4.6mm, 53.8mm, 0.5mm), 53.8mm]));
    let scavo_narice_dx = cutter(sphere(d: 3.4mm).move([4.6mm, pelle_y(4.6mm, 53.8mm, 0.5mm), 53.8mm]));

    let corpo_pieno = union([
        vaso_base,
        piega_sx, piega_dx,
        occhio_sx, occhio_dx,
        ruga_occhio_sup_sx, ruga_occhio_inf_sx,
        ruga_occhio_sup_dx, ruga_occhio_inf_dx,
        sopracciglio_sx, ciuffo_tempia_sx,
        sopracciglio_dx, ciuffo_tempia_dx,
        ponte_naso, punta_naso, ala_naso_sx, ala_naso_dx,
        zigomo_sx, zigomo_dx
    ]);

    corpo_pieno - scavo_bocca - scavo_narice_sx - scavo_narice_dx
}

// ============================================================================
// 2. FINITURE BLU (CORONA, COLLARE, PIEDE, MANICO A SPIRALE, VOLUTE E FREGI)
// ============================================================================

fn build_finiture_blu() -> Solid {
    // Corona superiore svasata (z = 97.5 -> 107 mm)
    let prof_rim = polygon([
        [20.2mm, 97.5mm],
        [28.5mm, 97.5mm],
        [30.8mm, 102.5mm],
        [28.8mm, 106.8mm],
        [20.2mm, 106.8mm]
    ]);
    let rim_sup = revolve(prof_rim);

    // Collare divisorio tra pancia e collo (z = 75.5 -> 80.5 mm)
    let prof_collare = polygon([
        [29.5mm, 75.5mm],
        [34.8mm, 76.2mm],
        [35.6mm, 78.2mm],
        [33.2mm, 80.5mm],
        [29.0mm, 80.0mm]
    ]);
    let collare = revolve(prof_collare);

    // Piedistallo inferiore svasato (z = 0 -> 6.8 mm)
    let prof_piede = polygon([
        [0mm, 0mm],
        [26.2mm, 0mm],
        [28.6mm, 3.2mm],
        [25.2mm, 6.8mm],
        [0mm, 6.8mm]
    ]);
    let piede = revolve(prof_piede);

    // Fascia inferiore modanata alla base della pancia
    let prof_fascia_inf = polygon([
        [30.5mm, 13.5mm],
        [34.5mm, 14.5mm],
        [36.5mm, 18.2mm],
        [32.8mm, 19.0mm]
    ]);
    let fascia_inf = revolve(prof_fascia_inf);

    // --- MANICO SINISTRO (-X) CON NERVATURA E SPIRALE APERTA ---
    let sez_manico = round2(rect([4.0mm, 8.2mm], align: "center"), 1.0mm);

    // Arco principale superiore che parte dal collo e scende fino al gomito
    let percorso_arco = spline([
        [-27.5mm, 0mm, 87.5mm],
        [-38.0mm, 0mm, 92.0mm],
        [-52.0mm, 0mm, 100.2mm],
        [-64.5mm, 0mm, 94.0mm],
        [-69.0mm, 0mm, 78.0mm],
        [-63.5mm, 0mm, 62.5mm],
        [-52.5mm, 0mm, 54.0mm]
    ], segments: 24);

    // Nervatura dorsale sporgente sull'arco del manico
    let dorso_manico = sweep(
        round2(rect([2.2mm, 9.6mm], align: "center"), 0.8mm),
        spline([
            [-38.5mm, 0mm, 92.3mm],
            [-52.5mm, 0mm, 100.8mm],
            [-65.2mm, 0mm, 94.5mm],
            [-69.8mm, 0mm, 78.0mm],
            [-64.2mm, 0mm, 62.2mm],
            [-53.0mm, 0mm, 53.6mm]
        ], segments: 24)
    );

    // Collarini di snodo (attacco collo e gomito centrale)
    let giunto_sup = rounded_box([5.8mm, 11.0mm, 11.0mm], r: 1.6mm, align: "center")
        .rotate([0deg, -25deg, 0deg])
        .move([-37.5mm, 0mm, 91.8mm]);

    let giunto_mid = rounded_box([10.5mm, 10.6mm, 5.4mm], r: 1.5mm, align: "center")
        .rotate([0deg, 32deg, 0deg])
        .move([-54.0mm, 0mm, 54.2mm]);

    // Spirale aperta inferiore costruita nel piano XY centrata sull'origine e poi posizionata sul manico
    let spirale_2d = polygon([
        [3.0mm, 10.0mm],
        [-5.5mm, 6.5mm],
        [-10.5mm, -1.0mm],
        [-10.5mm, -9.5mm],
        [-4.5mm, -15.5mm],
        [3.5mm, -15.5mm],
        [8.5mm, -10.5mm],
        [8.5mm, -3.5mm],
        [4.0mm, 0.2mm],
        [-1.0mm, -1.2mm],
        [-2.0mm, -5.2mm],
        [1.0mm, -7.2mm],
        [2.2mm, -5.2mm],
        [1.0mm, -3.4mm],
        [3.2mm, -2.5mm],
        [5.5mm, -4.5mm],
        [5.5mm, -9.2mm],
        [2.0mm, -12.5mm],
        [-3.5mm, -12.5mm],
        [-7.5mm, -8.2mm],
        [-7.5mm, -2.0mm],
        [-3.5mm, 4.0mm],
        [4.5mm, 7.2mm]
    ]);
    let spirale_ricciolo = extrude(spirale_2d, h: 7.8mm)
        .move([0mm, 0mm, -3.9mm])
        .rotate([-90deg, 0deg, 0deg])
        .move([-56.0mm, 0mm, 44.5mm]);

    let manico_completo = union([
        sweep(sez_manico, percorso_arco),
        dorso_manico,
        giunto_sup,
        giunto_mid,
        spirale_ricciolo
    ]);

    // --- FREGI FACCIALI BLU ADERENTI ALLA PELLE DEL VASO ---
    // 1. Cornice laterale superiore (tempia -> zigomo -> angolo bocca)
    let fregio_tempia_sx = sweep(
        profilo_organico(3.8mm, 4.4mm),
        spline([
            [-21.0mm, pelle_y(-21.0mm, 76.2mm, 1.0mm), 76.2mm],
            [-31.5mm, pelle_y(-31.5mm, 71.0mm, 1.2mm), 71.0mm],
            [-38.5mm, pelle_y(-38.5mm, 58.5mm, 1.2mm), 58.5mm],
            [-36.5mm, pelle_y(-36.5mm, 47.0mm, 1.2mm), 47.0mm],
            [-29.5mm, pelle_y(-29.5mm, 43.0mm, 1.0mm), 43.0mm]
        ], segments: 22)
    );

    // 2. Sperone uncinato che punta verso l'interno sotto lo zigomo
    let punta_zigomo_sx = sweep(
        profilo_organico(3.2mm, 3.8mm),
        spline([
            [-36.5mm, pelle_y(-36.5mm, 47.0mm, 1.2mm), 47.0mm],
            [-30.0mm, pelle_y(-30.0mm, 52.8mm, 1.3mm), 52.8mm],
            [-24.2mm, pelle_y(-24.2mm, 50.5mm, 0.8mm), 50.5mm]
        ], segments: 14),
        scale: 0.45
    );

    // 3. Cornice inferiore avvolgente dalla guancia fino alla voluta centrale sotto il mento
    let fregio_guancia_bassa_sx = sweep(
        profilo_organico(4.0mm, 4.6mm),
        spline([
            [-42.2mm, pelle_y(-42.2mm, 44.0mm, 1.1mm), 44.0mm],
            [-40.5mm, pelle_y(-40.5mm, 30.5mm, 1.2mm), 30.5mm],
            [-31.0mm, pelle_y(-31.0mm, 21.5mm, 1.2mm), 21.5mm],
            [-15.5mm, pelle_y(-15.5mm, 18.5mm, 1.2mm), 18.5mm],
            [-4.5mm, pelle_y(-4.5mm, 20.5mm, 1.2mm), 20.5mm]
        ], segments: 22)
    );

    // 4. Doppia voluta arricciata al centro del mento sotto il labbro inferiore
    let voluta_mento_sx = sweep(
        profilo_organico(3.2mm, 3.6mm),
        spline([
            [-4.5mm, pelle_y(-4.5mm, 20.5mm, 1.2mm), 20.5mm],
            [-4.2mm, pelle_y(-4.2mm, 24.5mm, 1.3mm), 24.5mm],
            [-9.5mm, pelle_y(-9.5mm, 25.8mm, 1.2mm), 25.8mm],
            [-12.5mm, pelle_y(-12.5mm, 23.0mm, 0.9mm), 23.0mm]
        ], segments: 16),
        scale: 0.55
    );
    let ricciolo_mento_basso_sx = sweep(
        profilo_organico(2.6mm, 3.0mm),
        spline([
            [-9.5mm, pelle_y(-9.5mm, 25.8mm, 1.1mm), 25.8mm],
            [-14.5mm, pelle_y(-14.5mm, 26.8mm, 1.0mm), 26.8mm],
            [-17.5mm, pelle_y(-17.5mm, 24.5mm, 0.7mm), 24.5mm]
        ], segments: 12),
        scale: 0.45
    );

    // 5. Cresta blu ad arco appoggiata sopra ciascuna ala del naso
    let arco_narice_sx = sweep(
        profilo_organico(2.6mm, 3.0mm),
        spline([
            [-3.5mm, pelle_y(-3.5mm, 57.5mm, 1.2mm), 57.5mm],
            [-7.2mm, pelle_y(-7.2mm, 58.6mm, 1.2mm), 58.6mm],
            [-10.5mm, pelle_y(-10.5mm, 56.2mm, 0.8mm), 56.2mm]
        ], segments: 12),
        scale: 0.55
    );

    let fregi_sx = union([
        fregio_tempia_sx,
        punta_zigomo_sx,
        fregio_guancia_bassa_sx,
        voluta_mento_sx,
        ricciolo_mento_basso_sx,
        arco_narice_sx
    ]);
    let fregi_dx = mirror(fregi_sx, [1, 0, 0]);

    union([
        rim_sup,
        collare,
        piede,
        fascia_inf,
        manico_completo,
        fregi_sx,
        fregi_dx
    ])
}

// ============================================================================
// 3. DETTAGLI ROSSI (LABBRA CARNOSE E FESSURE DEGLI OCCHI RIDENTI)
// ============================================================================

fn build_dettagli_rossi() -> Solid {
    // Labbro superiore largo con arco di Cupido pronunziato
    let labbro_sup = sweep(
        round2(rect([4.6mm, 5.2mm], align: "center"), 2.0mm),
        spline([
            [-29.2mm, pelle_y(-29.2mm, 44.2mm, 1.2mm), 44.2mm],
            [-19.5mm, pelle_y(-19.5mm, 46.8mm, 1.6mm), 46.8mm],
            [-8.2mm, pelle_y(-8.2mm, 48.8mm, 1.8mm), 48.8mm],
            [0.0mm, pelle_y(0.0mm, 46.5mm, 1.8mm), 46.5mm],
            [8.2mm, pelle_y(8.2mm, 48.8mm, 1.8mm), 48.8mm],
            [19.5mm, pelle_y(19.5mm, 46.8mm, 1.6mm), 46.8mm],
            [29.2mm, pelle_y(29.2mm, 44.2mm, 1.2mm), 44.2mm]
        ], segments: 26)
    );

    // Labbro inferiore ampio, basso e sorridente
    let labbro_inf = sweep(
        round2(rect([4.8mm, 5.4mm], align: "center"), 2.2mm),
        spline([
            [-29.2mm, pelle_y(-29.2mm, 44.2mm, 1.2mm), 44.2mm],
            [-25.0mm, pelle_y(-25.0mm, 33.0mm, 1.4mm), 33.0mm],
            [-13.5mm, pelle_y(-13.5mm, 27.2mm, 1.6mm), 27.2mm],
            [0.0mm, pelle_y(0.0mm, 26.0mm, 1.6mm), 26.0mm],
            [13.5mm, pelle_y(13.5mm, 27.2mm, 1.6mm), 27.2mm],
            [25.0mm, pelle_y(25.0mm, 33.0mm, 1.4mm), 33.0mm],
            [29.2mm, pelle_y(29.2mm, 44.2mm, 1.2mm), 44.2mm]
        ], segments: 26)
    );

    // Commessure labiali rialzate agli angoli
    let angolo_sx = sphere(d: 5.4mm).move([-29.2mm, pelle_y(-29.2mm, 44.2mm, 1.2mm), 44.2mm]);
    let angolo_dx = mirror(angolo_sx, [1, 0, 0]);

    // Mezzalune sottili degli occhi socchiusi ridenti (aderenti al bulbo oculare)
    let palpebra_sx = sweep(
        round2(rect([1.8mm, 2.2mm], align: "center"), 0.7mm),
        spline([
            [-8.2mm, pelle_y(-8.2mm, 62.6mm, 1.1mm), 62.6mm],
            [-15.5mm, pelle_y(-15.5mm, 65.2mm, 1.3mm), 65.2mm],
            [-22.2mm, pelle_y(-22.2mm, 62.0mm, 0.9mm), 62.0mm]
        ], segments: 18),
        scale: 0.45
    );
    let palpebra_dx = mirror(palpebra_sx, [1, 0, 0]);

    union([
        labbro_sup,
        labbro_inf,
        angolo_sx,
        angolo_dx,
        palpebra_sx,
        palpebra_dx
    ])
}

// ============================================================================
// 4. ORNAMENTI GIALLI/ORO (GRECA ESTERNA SUL COLLO + 24 DENTI ESPOSTI)
// ============================================================================

// Singolo modulo della greca aderente all'esterno del collo conico (r = 30.2 -> 25.8 mm)
fn modulo_greca_esterna() -> Solid {
    let barra = 1.6mm;
    let spessore = 1.6mm;
    let tilt = 15.5deg;

    let m1 = box([barra, spessore, 14.2mm], align: "center")
        .rotate([tilt, 0deg, 0deg])
        .move([-6.2mm, -28.4mm, 89.0mm]);

    let t1 = box([11.0mm, spessore, barra], align: "center")
        .rotate([tilt, 0deg, 0deg])
        .move([-1.5mm, -26.7mm, 95.4mm]);

    let m2 = box([barra, spessore, 9.4mm], align: "center")
        .rotate([tilt, 0deg, 0deg])
        .move([3.2mm, -27.9mm, 91.0mm]);

    let t2 = box([5.8mm, spessore, barra], align: "center")
        .rotate([tilt, 0deg, 0deg])
        .move([1.1mm, -28.9mm, 87.0mm]);

    let m3 = box([barra, spessore, 5.0mm], align: "center")
        .rotate([tilt, 0deg, 0deg])
        .move([-1.0mm, -28.3mm, 89.2mm]);

    let t3 = box([7.4mm, spessore, barra], align: "center")
        .rotate([tilt, 0deg, 0deg])
        .move([6.1mm, -30.2mm, 82.4mm]);

    union([m1, t1, m2, t2, m3, t3])
}

fn build_ornamenti_gialli() -> Solid {
    // 10 moduli della greca avvolti esternamente intorno al collo
    let greca_collo = polar_pattern(modulo_greca_esterna(), count: 10, angle: 360deg);

    // Arcata dentale superiore (12 denti ben visibili e scolpiti)
    let s1_sx = dente_organico(4.4mm, 7.0mm, 4.6mm).rotate([6deg, 0deg, 6deg]).move([-2.3mm, pelle_y(-2.3mm, 41.2mm, 0.2mm), 41.2mm]);
    let s2_sx = dente_organico(4.1mm, 6.8mm, 4.5mm).rotate([6deg, 0deg, 17deg]).move([-6.7mm, pelle_y(-6.7mm, 41.4mm, 0.2mm), 41.4mm]);
    let s3_sx = dente_organico(3.8mm, 6.5mm, 4.4mm).rotate([5deg, 0deg, 28deg]).move([-10.8mm, pelle_y(-10.8mm, 41.7mm, 0.2mm), 41.7mm]);
    let s4_sx = dente_organico(3.5mm, 6.1mm, 4.2mm).rotate([4deg, 0deg, 39deg]).move([-14.6mm, pelle_y(-14.6mm, 42.1mm, 0.2mm), 42.1mm]);
    let s5_sx = dente_organico(3.2mm, 5.6mm, 4.0mm).rotate([3deg, 0deg, 50deg]).move([-18.0mm, pelle_y(-18.0mm, 42.6mm, 0.2mm), 42.6mm]);
    let s6_sx = dente_organico(3.0mm, 5.0mm, 3.8mm).rotate([2deg, 0deg, 61deg]).move([-21.0mm, pelle_y(-21.0mm, 43.2mm, 0.2mm), 43.2mm]);

    let arcata_sup_sx = union([s1_sx, s2_sx, s3_sx, s4_sx, s5_sx, s6_sx]);
    let arcata_sup_dx = mirror(arcata_sup_sx, [1, 0, 0]);

    // Arcata dentale inferiore (12 denti ben visibili e scolpiti)
    let i1_sx = dente_organico(4.2mm, 6.8mm, 4.6mm).rotate([-6deg, 0deg, 6deg]).move([-2.2mm, pelle_y(-2.2mm, 34.4mm, 0.2mm), 34.4mm]);
    let i2_sx = dente_organico(4.0mm, 6.6mm, 4.5mm).rotate([-6deg, 0deg, 17deg]).move([-6.4mm, pelle_y(-6.4mm, 34.7mm, 0.2mm), 34.7mm]);
    let i3_sx = dente_organico(3.7mm, 6.3mm, 4.4mm).rotate([-5deg, 0deg, 28deg]).move([-10.4mm, pelle_y(-10.4mm, 35.2mm, 0.2mm), 35.2mm]);
    let i4_sx = dente_organico(3.4mm, 5.9mm, 4.2mm).rotate([-4deg, 0deg, 39deg]).move([-14.1mm, pelle_y(-14.1mm, 35.9mm, 0.2mm), 35.9mm]);
    let i5_sx = dente_organico(3.1mm, 5.4mm, 4.0mm).rotate([-3deg, 0deg, 50deg]).move([-17.4mm, pelle_y(-17.4mm, 36.8mm, 0.2mm), 36.8mm]);
    let i6_sx = dente_organico(2.9mm, 4.8mm, 3.8mm).rotate([-2deg, 0deg, 61deg]).move([-20.3mm, pelle_y(-20.3mm, 37.8mm, 0.2mm), 37.8mm]);

    let arcata_inf_sx = union([i1_sx, i2_sx, i3_sx, i4_sx, i5_sx, i6_sx]);
    let arcata_inf_dx = mirror(arcata_inf_sx, [1, 0, 0]);

    // Fondo interno arretrato dietro i denti (non copre mai le arcate dentali)
    let retro_denti = scale(sphere(d: 40.0mm), [1.18, 0.48, 0.50])
        .move([0mm, -34.0mm, 38.0mm]);

    union([
        greca_collo,
        arcata_sup_sx,
        arcata_sup_dx,
        arcata_inf_sx,
        arcata_inf_dx,
        retro_denti
    ])
}

// ============================================================================
// PARTI ESPORTABILI PER RENDERING MULTI-MATERIALE E STAMPA
// ============================================================================

part CorpoVerde {
    print { orient: "as-modeled", supports: "allow", material: "pla-green" };
    build_corpo_verde()
}

part FinitureBlu {
    print { orient: "as-modeled", supports: "allow", material: "pla-blue" };
    build_finiture_blu()
}

part DettagliRossi {
    print { orient: "as-modeled", supports: "allow", material: "pla-red" };
    build_dettagli_rossi()
}

part OrnamentiGialli {
    print { orient: "as-modeled", supports: "allow", material: "pla-yellow" };
    build_ornamenti_gialli()
}

assembly GiaraAviditaCompleta {
    instance corpo = CorpoVerde();
    instance blu = FinitureBlu();
    instance rosso = DettagliRossi();
    instance giallo = OrnamentiGialli();
    inspect "volume totale giara", volume(corpo) + volume(blu) + volume(rosso) + volume(giallo);
}