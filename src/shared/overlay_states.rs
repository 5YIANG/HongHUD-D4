macro_rules! overlay_states {
    ($define:ident) => {
        $define! {
            WaitingGame => "waiting_game", "neutral", "等待游戏切到前台";
            Idle => "idle", "idle", "待机 · 等待打开游戏面板";
            WaitingTemper => "waiting_temper", "idle", "回火配方 · 未确认可见的制作候选";
            TemperCandidates => "temper_candidates", "active", "回火配方 · 已标出攻略制作候选";
            WaitingEquipment => "waiting_equipment", "idle", "装备页 · 等待悬停装备";
            ReadingEquipment => "reading_equipment", "neutral", "装备页 · 读取中";
            EquipmentUnknown => "equipment_unknown", "neutral", "装备页 · 无法判断，请确认卡片完整";
            NoAffixMatch => "no_affix_match", "idle", "装备页 · 已读无命中";
            NoAffixTarget => "no_affix_target", "idle", "装备页 · 无对应攻略词条";
            OtherMarks => "other_marks", "neutral", "装备页 · 另有标记，请查看卡片";
            Affixes => "affixes", "active", "装备页 · 已识别目标词条";
            WaitingTalisman => "waiting_talisman", "idle", "护身符 · 当前方案无可确认的封印或神符";
            TalismanTargets => "talisman_targets", "active", "护身符 · 已显示攻略目标，已装待核";
            WaitingMercenary => "waiting_mercenary", "idle", "雇佣兵 · 未确认可见状态或攻略目标";
            MercenaryTargets => "mercenary_targets", "active", "雇佣兵 · 已对照可见状态和攻略目标";
            WaitingSoulShards => "waiting_soul_shards", "idle", "灵魂碎片 · 请检查方案和碎片遮挡";
            SoulShardTarget => "soul_shard_target", "active", "灵魂碎片 · 已标出攻略主碎片";
            WaitingExpertise => "waiting_expertise", "idle", "武器专精 · 未确认攻略行，请检查方案和遮挡";
            ExpertiseTarget => "expertise_target", "active", "武器专精 · 已标出攻略目标";
            WaitingWarplan => "waiting_warplan", "idle", "战争计划 · 正在定位分支或节点";
            WarplanTargets => "warplan_targets", "active", "战争计划 · 已标出可见攻略目标";
            MissingWarplan => "missing_warplan", "neutral", "战争计划 · 未确认本分支的攻略目标";
            WaitingAssignment => "waiting_assignment", "idle", "技能分配 · 请确认职业、攻略目标及底栏或兵器选择栏";
            ArsenalTarget => "arsenal_target", "active", "技能分配 · 已对照当前兵器选择和攻略目标";
            AssignmentTargets => "assignment_targets", "active", "技能分配 · 已对照技能栏与攻略位置";
            WaitingTree => "waiting_tree", "idle", "技能树 · 正在定位";
            TreeUnavailable => "tree_unavailable", "error", "技能定位模板缺失，请刷新配装或检查安装文件";
            Locked => "locked", "active", "技能树 · 已定位";
            WaitingParagon => "waiting_paragon", "idle", "巅峰盘 · 正在定位";
            ParagonLocked => "paragon_locked", "active", "巅峰盘 · 已定位";
            WaitingParagonClass => "waiting_paragon_class", "idle", "巅峰盘 · 请先打开角色面板确认职业";
            CaptureError => "capture_error", "error", "画面捕获失败，请检查游戏显示模式";
            RenderError => "render_error", "error", "高亮提交失败，已隐藏旧标记，正在重试";
            ClassMismatch => "class_mismatch", "error", "游戏职业与配装不符，请切换角色或配装";
        }
    };
}
